package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Actual native parent, child VM state and independent per-server-tick budgets. */
public final class NestedChildParity {
    private static int[] read(ByteBuffer input, int length) {
        int[] words = new int[length];
        for (int i = 0; i < length; i++) words[i] = input.getInt();
        return words;
    }

    private static void equal(int expected, int actual, String label) {
        if (expected != actual) throw new AssertionError(label + ": " + expected + " != " + actual);
    }

    private static void words(int[] expected, int[] actual, String label) {
        equal(expected.length, actual.length, label + " length");
        for (int i = 0; i < expected.length; i++) equal(expected[i], actual[i], label + " word " + i);
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        equal(0x434c5356, input.getInt(), "magic");
        equal(1, input.getInt(), "version");
        var workspace = new RedstoneWorkspace();
        int boards = 0, ticks = 0, serverTicks = 0, pending = 0, exhausted = 0, settled = 0;
        long cells = 0, busFields = 0, childFields = 0;
        while (input.hasRemaining()) {
            int size = input.getInt();
            int[] indices = read(input, input.getInt());
            int[] initial = read(input, indices.length * 8);
            int[] alus = read(input, input.getInt());
            int[] routes = read(input, input.getInt() * 7);
            int[] childFrame = read(input, input.getInt());
            int[] channels = read(input, input.getInt());
            if (!workspace.InitializeNestedChips(size, indices, initial, alus, routes, childFrame))
                throw new AssertionError("initial " + boards);
            equal(childFrame[0], workspace.NestedChildCount(), "child count");
            if (workspace.InitializeNestedWires(size, indices, initial, alus, routes)
                || workspace.Checkpoint().length != 0 || workspace.CheckpointMotion().length != 0
                || workspace.CheckpointInventory().length != 0 || workspace.Advance(new int[0], 0).length != 0
                || workspace.SettleBudget(1).length != 0)
                throw new AssertionError("incomplete recursive state exposed");
            int[] invalid = childFrame.clone();
            invalid[invalid.length - 1] = Integer.MAX_VALUE;
            if (workspace.InitializeNestedChips(size, indices, initial, alus, routes, invalid)
                || !Arrays.equals(initial, workspace.Snapshot()))
                throw new AssertionError("late invalid child escaped");
            int steps = input.getInt();
            for (int step = 0; step < steps; step++) {
                String label = "case " + boards + " tick " + step;
                if (input.getInt() != 0) {
                    workspace.NewNestedTick();
                    serverTicks++;
                }
                int changes = input.getInt();
                for (int i = 0; i < changes; i++)
                    if (!workspace.SetPortInput(input.getInt(), input.getInt())) throw new AssertionError(label + " input");
                if (!workspace.Step()) throw new AssertionError(label + " rejected");
                int[] actual = workspace.Snapshot();
                int[] expected = read(input, indices.length * 8);
                words(expected, actual, label + " parent");
                for (int index : alus) {
                    equal(input.getInt(), workspace.NestedPending(index) ? 1 : 0, label + " pending " + index);
                    busFields++;
                    for (int face = 0; face < 6; face++) {
                        for (int channel : channels) {
                            equal(input.getInt(), workspace.NestedBusLevel(index, face, channel), label + " channel " + index + "/" + face + "/" + channel);
                            busFields++;
                        }
                    }
                }
                int child = 0;
                for (int i = 0; i < alus.length; i++) {
                    equal(input.getInt(), workspace.NestedUnstable(alus[i]) ? 1 : 0, label + " unstable " + alus[i]);
                    busFields++;
                    int count = input.getInt();
                    for (int j = 0; j < count; j++, child++) {
                        int[] state = read(input, input.getInt());
                        int[] current = workspace.InspectNestedChild(child);
                        words(state, current, label + " child " + child);
                        childFields += state.length;
                        if (state[1] != 0) pending++;
                        if (state[1] != 0 && state[0] == 0) exhausted++;
                        if (state[2] != 0) settled++;
                    }
                }
                equal(childFrame[0], child, label + " children checked");
                if (step % 17 == 5) {
                    if (workspace.InitializeNestedChips(size, indices, initial, alus, routes, invalid)
                        || !Arrays.equals(expected, workspace.Snapshot()))
                        throw new AssertionError(label + " invalid live replacement");
                }
                cells += expected.length;
                ticks++;
            }
            boards++;
        }
        equal(48, boards, "boards");
        equal(3456, ticks, "ticks");
        if (pending == 0 || exhausted == 0 || settled == 0 || serverTicks == ticks) throw new AssertionError("missing budget coverage");
        if (!workspace.Initialize(4, new int[]{0}, new int[]{1,0,0,0,0,0,0,0}) || workspace.NestedChildCount() != 0
            || workspace.InspectNestedChild(0).length != 0 || !workspace.Step())
            throw new AssertionError("child state leaked into static workspace");
        System.out.printf("Nested child parity: %d boards, %d ticks, %d server ticks, %d parent cell fields, %d channel/scheduler fields, %d child fields, %d pending, %d exhausted, %d settled%n",
            boards, ticks, serverTicks, cells, busFields, childFields, pending, exhausted, settled);
    }
}
