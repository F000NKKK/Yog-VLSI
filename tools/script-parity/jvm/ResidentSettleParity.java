package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Resident batches evolve the JVM state without importing the native result. */
public final class ResidentSettleParity {
    private static int[] read(ByteBuffer input, int count) {
        int[] values = new int[count];
        for (int i = 0; i < count; i++) values[i] = input.getInt();
        return values;
    }

    private static void equal(int[] expected, int[] actual, String description) {
        if (expected.length != actual.length)
            throw new AssertionError(description + ": expected length " + expected.length + ", got " + actual.length);
        for (int i = 0; i < expected.length; i++) {
            if (expected[i] != actual[i])
                throw new AssertionError(description + ", field " + i + ": expected " + expected[i] + ", got " + actual[i]);
        }
    }

    private static void validateFramesAndOwnership() {
        var first = new RedstoneWorkspace();
        var second = new RedstoneWorkspace();
        int[] indices = {0, 1, 2};
        int[] state = {23,0,0,0,0,0,0,0, 279,0,0,0,0,0,0,0, 535,0,0,0,0,0,0,0};
        if (!first.Initialize(4, indices, state) || !second.Initialize(4, indices, state))
            throw new AssertionError("initialization failed");
        // Quiet with all input zero. A repeated value must not wake it.
        int[] quiet = {0,1,1,0,2,0};
        first.Advance(new int[0], 32);
        equal(quiet, first.Advance(new int[]{0,0}, 32), "unchanged input preserves quiet");
        int[] before = first.Snapshot();

        // Every malformed frame starts with a valid changed input when
        // possible: partial mutation would otherwise escape detection.
        int[][] invalid = {{0,15,1,15}, {0,15,2,16}, {0,15,0,1},
            {2,15,0,1}, {0,15,63,1}, {0,15,2}, {-1,1}};
        for (int[] update : invalid) {
            equal(new int[0], first.Advance(update, 32), "reject malformed update");
            equal(before, first.Snapshot(), "invalid update mutated state");
            equal(quiet, first.Advance(new int[0], 32), "invalid update changed quiet");
        }
        equal(new int[0], first.Advance(new int[]{0,15}, -1), "negative budget");
        equal(before, first.Snapshot(), "negative budget mutated state");

        // A permitted update with budget zero must commit the input but not
        // advance any electrical cell state.
        equal(new int[]{0,0,1,0,2,0}, first.Advance(new int[]{0,15,2,7}, 0), "zero budget");
        int[] afterInput = before.clone();
        afterInput[5] = 15;
        afterInput[21] = 7;
        equal(afterInput, first.Snapshot(), "zero budget changed more than ports");
        equal(state, second.Snapshot(), "separate workspace was mutated");
        first.Advance(new int[0], 32);

        first.Invalidate();
        equal(new int[0], first.Advance(new int[]{0,1}, 32), "invalidated workspace");
        equal(new int[0], first.Snapshot(), "invalidated snapshot");
        if (first.PortOutput(1) != 0 || first.Step() || first.SetPortInput(0, 1))
            throw new AssertionError("stale topology remains usable");
        if (first.Initialize(4, new int[]{0}, new int[]{18,0,0,0,0,0,0,0}))
            throw new AssertionError("unsupported block accepted");
        equal(new int[0], first.Advance(new int[0], 32), "failed replacement resurrected old topology");
        if (!first.Initialize(4, new int[]{0,1}, Arrays.copyOf(state, 16)))
            throw new AssertionError("valid replacement rejected");
        equal(new int[]{0,0,1,0}, first.Advance(new int[0], 0), "old output rank survived replacement");
        equal(state, second.Snapshot(), "invalidating or replacing one instance affected another");
    }

    public static void main(String[] args) throws Exception {
        validateFramesAndOwnership();
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x53455256 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected resident fixture");
        var workspace = new RedstoneWorkspace();
        int circuits = 0, batches = 0, ticks = 0, zeroQuiet = 0, zeroDirty = 0;
        long beforeWords = 0, replyWords = 0, checkedFields = 0;
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt();
            boolean hasTicked = data.getInt() != 0;
            int iterations = data.getInt();
            int[] indices = read(data, count), initial = read(data, count * 8);
            workspace.Invalidate();
            if (!workspace.Initialize(size, indices, initial))
                throw new AssertionError("initialization rejected circuit " + circuits);
            workspace.ResumeClock(hasTicked);
            equal(initial, workspace.Snapshot(), "initial snapshot");
            for (int iteration = 0; iteration < iterations; iteration++) {
                int budget = data.getInt(), updateCount = data.getInt();
                int[] updates = read(data, updateCount * 2);
                int[] expected = read(data, data.getInt());
                int[] actual = workspace.Advance(updates, budget);
                String at = "circuit " + circuits + ", batch " + iteration;
                equal(expected, actual, "projection " + at);
                equal(read(data, count * 8), workspace.Snapshot(), "snapshot " + at);
                if (actual[0] == 0 && actual[1] == 1) zeroQuiet++;
                if (actual[0] == 0 && actual[1] == 0 && budget == 0) zeroDirty++;
                ticks += actual[0];
                batches++;
                beforeWords += updates.length;
                replyWords += actual.length;
                checkedFields += (long) count * 8 + actual.length;
            }
            circuits++;
        }
        if (zeroQuiet == 0 || zeroDirty == 0) throw new AssertionError("missing quiet/zero-budget scenarios");
        System.out.printf("%d topology initializations, %d resident batches, %d ticks, %d quiet zero-step, %d dirty zero-budget, %d input words, %d output words, %d checked fields%n",
            circuits, batches, ticks, zeroQuiet, zeroDirty, beforeWords, replyWords, checkedFields);
    }
}
