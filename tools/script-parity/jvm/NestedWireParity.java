package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Fixed-geometry nested ALUs; actual native bus levels and pending set. */
public final class NestedWireParity {
    private static int[] read(ByteBuffer input, int length) {
        int[] words = new int[length];
        for (int i = 0; i < length; i++) words[i] = input.getInt();
        return words;
    }

    private static void equal(int expected, int actual, String label) {
        if (expected != actual) throw new AssertionError(label + ": " + expected + " != " + actual);
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        equal(0x42534c56, input.getInt(), "magic");
        equal(1, input.getInt(), "version");
        var workspace = new RedstoneWorkspace();
        int boards = 0, ticks = 0, channelsSeen = 0, pendingSeen = 0;
        long cells = 0, channelFields = 0;
        while (input.hasRemaining()) {
            int size = input.getInt();
            int[] indices = read(input, input.getInt());
            int[] initial = read(input, indices.length * 8);
            int[] alus = read(input, input.getInt());
            int[] routes = read(input, input.getInt() * 7);
            int[] channels = read(input, input.getInt());
            if (!workspace.InitializeNestedWires(size, indices, initial, alus, routes))
                throw new AssertionError("initial " + boards);
            if (workspace.Initialize(size, indices, initial) || workspace.InitializeMotion(size, indices, initial)
                || workspace.InitializeInventory(size, indices, initial, new int[0], new int[0], 0L)
                || workspace.Checkpoint().length != 0 || workspace.CheckpointMotion().length != 0
                || workspace.CheckpointInventory().length != 0 || workspace.Advance(new int[0], 0).length != 0
                || workspace.SettleBudget(1).length != 0)
                throw new AssertionError("incomplete nested wire state exposed");
            int[] invalid = routes.clone();
            invalid[invalid.length - 1] = 65536;
            if (workspace.InitializeNestedWires(size, indices, initial, alus, invalid)
                || !Arrays.equals(initial, workspace.Snapshot()))
                throw new AssertionError("late invalid route escaped");
            int steps = input.getInt();
            for (int step = 0; step < steps; step++) {
                String label = "case " + boards + " tick " + step;
                int changes = input.getInt();
                for (int i = 0; i < changes; i++)
                    if (!workspace.SetPortInput(input.getInt(), input.getInt())) throw new AssertionError(label + " input");
                if (!workspace.Step()) throw new AssertionError(label + " rejected");
                int[] actual = workspace.Snapshot();
                int[] expected = read(input, indices.length * 8);
                equal(expected.length, actual.length, label + " state size");
                for (int i = 0; i < expected.length; i++)
                    equal(expected[i], actual[i], label + " cell " + indices[i / 8] + " field " + i % 8);
                for (int index : alus) {
                    int pending = input.getInt();
                    equal(pending, workspace.NestedPending(index) ? 1 : 0, label + " pending " + index);
                    pendingSeen += pending;
                    channelFields++;
                    for (int face = 0; face < 6; face++) {
                        for (int channel : channels) {
                            int level = input.getInt();
                            equal(level, workspace.NestedBusLevel(index, face, channel), label + " channel " + index + "/" + face + "/" + channel);
                            if (level != 0) channelsSeen++;
                            channelFields++;
                        }
                    }
                }
                if (step % 11 == 3) {
                    // A late bad route cannot replace active bus levels or
                    // pending scheduling. Subsequent ticks check both.
                    if (workspace.InitializeNestedWires(size, indices, initial, alus, invalid)
                        || !Arrays.equals(expected, workspace.Snapshot()))
                        throw new AssertionError(label + " invalid live replacement");
                }
                cells += expected.length;
                ticks++;
            }
            boards++;
        }
        equal(48, boards, "boards");
        equal(2304, ticks, "ticks");
        if (channelsSeen == 0 || pendingSeen == 0) throw new AssertionError("empty fixture");
        if (!workspace.Initialize(4, new int[]{0}, new int[]{1,0,0,0,0,0,0,0}) || workspace.NestedPending(0)
            || workspace.NestedBusLevel(0, 0, 0) != 0 || !workspace.Step())
            throw new AssertionError("nested state leaked into static workspace");
        System.out.printf("Nested wire parity: %d boards, %d ticks, %d cell fields, %d channel/pending fields, %d nonzero channels, %d pending%n",
            boards, ticks, cells, channelFields, channelsSeen, pendingSeen);
    }
}
