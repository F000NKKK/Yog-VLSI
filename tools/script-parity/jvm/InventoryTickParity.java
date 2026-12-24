package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Full native tick with item movement, electrical decisions, and comparators. */
public final class InventoryTickParity {
    record Tick(int[] indices, int[] cells, InventoryParity.State inventory) {
        static Tick read(ByteBuffer input) {
            int count = input.getInt();
            int[] indices = new int[count];
            for (int i = 0; i < count; i++) indices[i] = input.getInt();
            int[] cells = new int[count * 8];
            for (int i = 0; i < cells.length; i++) cells[i] = input.getInt();
            return new Tick(indices, cells, InventoryParity.State.read(input, count));
        }

        long verify(RedstoneWorkspace workspace, String label) {
            int[] actualIndices = workspace.SnapshotIndices();
            InventoryParity.equal(indices.length, actualIndices.length, label + " indices");
            int[] actual = workspace.Snapshot();
            InventoryParity.equal(cells.length, actual.length, label + " state size");
            for (int i = 0; i < actual.length; i++)
                InventoryParity.equal(cells[i], actual[i], label + " cell " + indices[i / 8] + " field " + i % 8);
            InventoryParity.equal(inventory.rng(), workspace.InventoryRandomState(), label + " rng");
            long fields = actual.length + 1;
            for (int i = 0; i < indices.length; i++) {
                InventoryParity.equal(indices[i], actualIndices[i], label + " cell index " + i);
                int[] slots = inventory.slots()[i];
                InventoryParity.equal(slots.length / 2, workspace.InventorySlotCount(i), label + " slot count " + i);
                fields += 2;
                for (int j = 0; j < slots.length / 2; j++) {
                    InventoryParity.equal(slots[j * 2], workspace.InventoryItem(i, j), label + " slot id " + i + "/" + j);
                    InventoryParity.equal(slots[j * 2 + 1], workspace.InventoryQuantity(i, j), label + " slot count " + i + "/" + j);
                    fields += 2;
                }
            }
            return fields;
        }
    }

    private static int[] ranksOf(Tick tick, int kind) {
        return java.util.stream.IntStream.range(0, tick.indices().length)
            .filter(rank -> tick.cells()[rank * 8] % 256 == kind)
            .map(rank -> tick.indices()[rank]).toArray();
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        InventoryParity.equal(0x544e4956, input.getInt(), "magic");
        InventoryParity.equal(2, input.getInt(), "version");
        var workspace = new RedstoneWorkspace();
        int cases = 0, ticks = 0, mixedTicks = 0, changed = 0, cableTicks = 0, cableMoves = 0, portMoves = 0;
        long fields = 0;
        while (input.hasRemaining()) {
            int size = input.getInt();
            int[] capacities = new int[input.getInt()];
            for (int i = 0; i < capacities.length; i++) capacities[i] = input.getInt();
            Tick initial = Tick.read(input);
            int[] indices = initial.indices();
            int[] slots = initial.inventory().packedSlots();
            if (!workspace.InitializeInventory(size, indices, initial.cells(), capacities, slots, initial.inventory().rng()))
                throw new AssertionError("inventory initialize rejected " + cases);
            if (cases >= 112 && (workspace.Initialize(size, indices, initial.cells())
                || workspace.InitializeMotion(size, indices, initial.cells())))
                throw new AssertionError("analog escaped into unversioned static/motion mode");
            if (workspace.Checkpoint().length != 0 || workspace.CheckpointMotion().length != 0
                || workspace.Advance(new int[0], 1).length != 0 || workspace.AdvanceMotion(new int[0], 1).length != 0
                || workspace.SettleBudget(1).length != 0 || workspace.SettleMotionBudget(1).length != 0)
                throw new AssertionError("incomplete inventory checkpoint exposed");
            int[] invalidSlots = slots.clone();
            invalidSlots[invalidSlots.length - 1] = 256;
            if (workspace.InitializeInventory(size, indices, initial.cells(), capacities, invalidSlots, initial.inventory().rng()))
                throw new AssertionError("overfull electrical inventory accepted " + cases);
            fields += initial.verify(workspace, "initial and rejected replacement " + cases);
            Tick previous = initial;
            int steps = input.getInt();
            for (int step = 0; step < steps; step++) {
                int changes = input.getInt();
                for (int i = 0; i < changes; i++)
                    if (!workspace.SetPortInput(input.getInt(), input.getInt())) throw new AssertionError("port input");
                if (!workspace.Step()) throw new AssertionError("step rejected " + cases + "/" + step);
                Tick after = Tick.read(input);
                fields += after.verify(workspace, "case " + cases + " tick " + step);
                if (!Arrays.equals(indices, after.indices())) changed++;
                if (cases >= 112) {
                    if (!Arrays.equals(ranksOf(previous, 25), ranksOf(after, 25))) cableMoves++;
                    if (!Arrays.equals(ranksOf(previous, 26), ranksOf(after, 26))) portMoves++;
                }
                previous = after;
                indices = after.indices();
                if (step % 7 == 0) {
                    int[] checkpoint = workspace.CheckpointInventory();
                    var reopened = new RedstoneWorkspace();
                    if (!reopened.RestoreInventory(checkpoint) || !Arrays.equals(checkpoint, reopened.CheckpointInventory()))
                        throw new AssertionError("checkpoint failed " + cases + "/" + step);
                    after.verify(reopened, "reopened " + cases + " tick " + step);
                    workspace = reopened;
                }
                if (cases >= 112) cableTicks++;
                else if (cases >= 64) mixedTicks++;
                ticks++;
            }
            cases++;
        }
        if (!workspace.Initialize(4, new int[] {0}, new int[] {1, 0, 0, 0, 0, 0, 0, 0})
            || workspace.InventorySlotCount(0) != 0 || workspace.Checkpoint().length != 10
            || workspace.CheckpointInventory().length != 0 || workspace.AdvanceInventory(new int[0], 1).length != 0)
            throw new AssertionError("inventory state leaked into static reinitialization");
        InventoryParity.equal(136, cases, "cases");
        InventoryParity.equal(4896, ticks, "ticks");
        InventoryParity.equal(1728, mixedTicks, "mixed ticks");
        InventoryParity.equal(864, cableTicks, "analog cable ticks");
        if (cableMoves == 0 || portMoves == 0) throw new AssertionError("no actual analog cable and port movement");
        if (changed == 0) throw new AssertionError("no geometry changes");
        System.out.printf("Inventory full tick parity: %d boards, %d ticks (%d mixed, %d cable), %d changed geometries (%d cable moves, %d analog port moves), %d exact state fields%n",
            cases, ticks, mixedTicks, cableTicks, changed, cableMoves, portMoves, fields);
    }
}
