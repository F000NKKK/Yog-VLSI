package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;
import vlsi.parity.InventoryTickParity.Tick;

/** Native settle/reopen/replay comparison; no host retry after an uncertain mutation. */
public final class InventoryBatchParity {
    private static void reply(int[] actual, Tick expected, int steps, int quiet, String label) {
        InventoryParity.equal(steps, actual[0], label + " steps");
        InventoryParity.equal(quiet, actual[1], label + " quiet");
        int at = 2;
        for (int i = 0; i < expected.indices().length; i++) {
            int code = expected.cells()[i * 8];
            if (code % 256 == 23 && code / 256 % 3 != 0) {
                InventoryParity.equal(expected.indices()[i], actual[at++], label + " output id");
                InventoryParity.equal(expected.cells()[i * 8 + 1], actual[at++], label + " output power");
            }
        }
        InventoryParity.equal(at, actual.length, label + " reply shape");
    }

    private static RedstoneWorkspace reopen(int[] frame) {
        var workspace = new RedstoneWorkspace();
        if (!workspace.RestoreInventory(frame) || !Arrays.equals(frame, workspace.CheckpointInventory()))
            throw new AssertionError("checkpoint round trip");
        return workspace;
    }

    private static void reject(RedstoneWorkspace workspace, int[] frame) {
        for (int kind = 0; kind < 4; kind++) {
            int[] bad = frame.clone();
            switch (kind) {
                case 0 -> bad[0] = 2;
                case 1 -> bad[4] = Integer.MAX_VALUE;
                case 2 -> bad[bad.length - 1] = 256;
                default -> bad = Arrays.copyOf(bad, bad.length - 1);
            }
            if (workspace.RestoreInventory(bad) || !Arrays.equals(frame, workspace.CheckpointInventory()))
                throw new AssertionError("bad checkpoint escaped " + kind);
        }
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        InventoryParity.equal(0x424e4956, input.getInt(), "magic");
        InventoryParity.equal(1, input.getInt(), "version");
        int cases = 0, batches = 0, stepsTotal = 0, quietTotal = 0, dirtyZero = 0, reopened = 0, recovered = 0, changed = 0;
        long fields = 0;
        while (input.hasRemaining()) {
            int size = input.getInt();
            int[] capacities = new int[input.getInt()];
            for (int i = 0; i < capacities.length; i++) capacities[i] = input.getInt();
            Tick initial = Tick.read(input);
            var workspace = new RedstoneWorkspace();
            if (!workspace.InitializeInventory(size, initial.indices(), initial.cells(), capacities, initial.inventory().packedSlots(), initial.inventory().rng()))
                throw new AssertionError("initial");
            fields += initial.verify(workspace, "initial " + cases);
            int[] indices = initial.indices();
            int count = input.getInt();
            for (int batch = 0; batch < count; batch++) {
                int budget = input.getInt();
                int[] changes = new int[input.getInt() * 2];
                for (int i = 0; i < changes.length; i++) changes[i] = input.getInt();
                int steps = input.getInt(), quiet = input.getInt(), ticked = input.getInt();
                Tick expected = Tick.read(input);
                String label = "case " + cases + " batch " + batch;
                int[] before = workspace.CheckpointInventory();
                int[] actual = workspace.AdvanceInventory(changes, budget);
                if (actual.length < 2) throw new AssertionError("advance rejected " + label);
                reply(actual, expected, steps, quiet, label);
                fields += expected.verify(workspace, label);
                int[] checkpoint = workspace.CheckpointInventory();
                InventoryParity.equal(quiet, checkpoint[1], label + " checkpoint quiet");
                InventoryParity.equal(ticked, checkpoint[2], label + " checkpoint clock");
                if (batch % 8 == 0) {
                    // Simulate losing a successful reply: discard the mutated
                    // workspace, restore the authoritative frame, replay once.
                    var replay = reopen(before);
                    int[] replayReply = replay.AdvanceInventory(changes, budget);
                    if (!Arrays.equals(actual, replayReply) || !Arrays.equals(checkpoint, replay.CheckpointInventory()))
                        throw new AssertionError("once-only replay " + label);
                    workspace = replay;
                    recovered++;
                } else if (batch % 5 == 0) {
                    reject(workspace, checkpoint);
                    workspace = reopen(checkpoint);
                    reopened++;
                }
                if (!Arrays.equals(indices, expected.indices())) changed++;
                indices = expected.indices();
                if (quiet == 1) quietTotal++;
                if (budget == 0 && quiet == 0) dirtyZero++;
                stepsTotal += steps;
                batches++;
            }
            cases++;
        }
        InventoryParity.equal(48, cases, "cases");
        InventoryParity.equal(1728, batches, "batches");
        if (changed == 0 || quietTotal == 0 || dirtyZero == 0 || recovered == 0) throw new AssertionError("missing coverage");
        System.out.printf("Inventory batches: %d boards, %d batches, %d steps, %d quiet, %d dirty zero-step, %d changed geometries, %d reopens, %d once-only replays, %d exact fields%n",
            cases, batches, stepsTotal, quietTotal, dirtyZero, changed, reopened, recovered, fields);
    }
}
