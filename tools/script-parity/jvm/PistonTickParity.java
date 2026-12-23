package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Native complete tick snapshots including variable geometry, not a single action. */
public final class PistonTickParity {
    private record Board(int[] indices, int[] state) {
        static Board read(ByteBuffer data) {
            int count = data.getInt();
            int[] indices = new int[count], state = new int[count * 8];
            for (int i = 0; i < count; i++) {
                indices[i] = data.getInt();
                for (int field = 0; field < 8; field++) state[i * 8 + field] = data.getInt();
            }
            return new Board(indices, state);
        }

        void verify(RedstoneWorkspace workspace, String label) {
            int[] actualIndices = workspace.SnapshotIndices();
            if (!Arrays.equals(indices, actualIndices)) {
                int at = Arrays.mismatch(indices, actualIndices);
                throw new AssertionError(label + " geometry at rank " + at + ", expected count " + indices.length
                    + ", actual " + actualIndices.length + ", expected "
                    + (at < indices.length ? indices[at] : "end") + ", actual "
                    + (at < actualIndices.length ? actualIndices[at] : "end"));
            }
            int[] actual = workspace.Snapshot();
            if (!Arrays.equals(state, actual)) {
                int at = Arrays.mismatch(state, actual);
                throw new AssertionError(label + " cell " + indices[at / 8] + " field " + at % 8
                    + ", expected " + state[at] + ", actual " + actual[at]);
            }
        }
    }

    private static void serviceGuard() {
        var workspace = new RedstoneWorkspace();
        int[] indices = {0, 1};
        int[] state = new int[16];
        state[0] = 18 + 2 * 256;
        state[8] = 1;
        if (workspace.Initialize(4, indices, state)) throw new AssertionError("static route accepted piston");
        if (!workspace.InitializeMotion(4, indices, state)) throw new AssertionError("motion route rejected piston");
        if (workspace.Checkpoint().length != 0 || workspace.Advance(new int[0], 1).length != 0
            || workspace.SettleBudget(1).length != 0) throw new AssertionError("static frame allowed on dynamic board");
        int[] checkpoint = workspace.CheckpointMotion();
        if (checkpoint.length != 22 || checkpoint[0] != 1 || checkpoint[3] != 2 || checkpoint[4] != 0 || checkpoint[13] != 1)
            throw new AssertionError("wrong dynamic geometry frame");
        state[0] = 20;
        if (workspace.InitializeMotion(4, indices, state)) throw new AssertionError("unsupported container accepted");
        state[0] = 18 + 8 * 256;
        if (workspace.InitializeMotion(4, indices, state)) throw new AssertionError("invalid facing accepted");
        state[0] = 19 + 8192;
        if (workspace.InitializeMotion(4, indices, state)) throw new AssertionError("invalid head accepted");
        if (workspace.Snapshot()[0] != 18 + 2 * 256) throw new AssertionError("failed init lost previous board");
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x4b545056 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected piston tick fixture");
        serviceGuard();
        int cases = 0, ticks = 0, topologyChanges = 0;
        long checked = 0;
        while (data.hasRemaining()) {
            int size = data.getInt(), steps = data.getInt();
            Board before = Board.read(data);
            var workspace = new RedstoneWorkspace();
            if (!workspace.InitializeMotion(size, before.indices(), before.state()))
                throw new AssertionError("motion init " + cases);
            before.verify(workspace, "initial " + cases);
            for (int tick = 0; tick < steps; tick++) {
                int inputs = data.getInt();
                for (int port = 0; port < inputs; port++) {
                    if (!workspace.SetPortInput(data.getInt(), data.getInt()))
                        throw new AssertionError("port input " + cases + "/" + tick);
                }
                if (!workspace.Step()) throw new AssertionError("step " + cases + "/" + tick);
                Board after = Board.read(data);
                after.verify(workspace, "case " + cases + " tick " + tick);
                if (!Arrays.equals(before.indices(), after.indices())) topologyChanges++;
                checked += after.state().length;
                before = after;
                ticks++;
            }
            cases++;
        }
        if (topologyChanges == 0) throw new AssertionError("no geometry changes tested");
        System.out.printf("%d native/JVM dynamic circuits, %d ticks, %d changed topologies, %d exact cell-state fields%n",
            cases, ticks, topologyChanges, checked);
        System.out.println("static/dynamic frames isolated; checkpoint indices verified; rejected import preserves old board");
    }
}
