package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Random;
import vlsi.parity.NestedChipFrameScript.NestedChipFrame;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Native settle and complete diagnostic tree, including nested VM budgets. */
public final class NestedRecursiveParity {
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

    // Every nonempty subtree denotes a real nested board. The node format
    // includes each child's independent state followed by a subtree length.
    private static int depth(int[] tree, int start, int end, int channels) {
        if (start == end) return 0;
        int at = start;
        int alus = tree[at++];
        at += alus * (3 + 6 * channels);
        int children = tree[at++];
        int depth = 1;
        for (int i = 0; i < children; i++) {
            int own = tree[at++];
            at += own;
            int subtree = tree[at++];
            depth = Math.max(depth, 1 + depth(tree, at, at + subtree, channels));
            at += subtree;
        }
        equal(end, at, "tree boundary");
        return depth;
    }

    private static int activeDepth(int[] tree, int start, int end, int channels) {
        if (start == end) return 0;
        int at = start;
        int alus = tree[at++];
        at += alus * (3 + 6 * channels);
        int children = tree[at++];
        int depth = 1;
        for (int i = 0; i < children; i++) {
            int own = tree[at++];
            int hasTicked = tree[at + 4 + tree[at + 3] + 1];
            at += own;
            int subtree = tree[at++];
            if (hasTicked != 0 && subtree > 0) {
                depth = Math.max(depth, 1 + activeDepth(tree, at, at + subtree, channels));
            }
            at += subtree;
        }
        return depth;
    }

    // Frame slicing owns the storage, independently of the caller's backing
    // packet. Header failures must not replace a previously decoded frame.
    private static void checkDetachedFrames() {
        var random = new Random(0x564c5349L);
        var decoded = new NestedChipFrame();
        int rejected = 0;
        for (int n = 0; n < 1024; n++) {
            int offset = n % 8;
            int count = n % 17;
            int alus = n % 5;
            int routes = alus == 0 ? 0 : 7 * (n % 11);
            int descendants = alus == 0 ? 0 : n % 23;
            int end = offset + 11 + count * 9 + alus + routes + descendants;
            int[] packet = new int[end + n % 4];
            for (int i = 0; i < packet.length; i++) packet[i] = random.nextInt();
            int[] header = {n, n, 8, count, 0, 0, alus == 0 ? n % 2 : 0,
                            alus == 0 ? (n / 5) % 2 : 0, alus, routes, descendants};
            System.arraycopy(header, 0, packet, offset, header.length);
            int at = offset + header.length;
            int[][] expected = new int[5][];
            int[] lengths = {count, count * 8, alus, routes, descendants};
            for (int i = 0; i < lengths.length; i++) {
                expected[i] = Arrays.copyOfRange(packet, at, at + lengths[i]);
                at += lengths[i];
            }
            equal(end, decoded.Read(packet, offset), "detached frame end");
            equal(n, decoded.Budget, "detached frame budget");
            equal(8, decoded.Size, "detached frame size");
            equal(header[6], decoded.HasTicked ? 1 : 0, "detached frame clock");
            equal(header[7], decoded.Quiet ? 1 : 0, "detached frame quiet");
            equal(0, decoded.Inputs.length, "detached input count");
            equal(0, decoded.Outputs.length, "detached output count");
            int[][] actual = {decoded.Indices, decoded.Cells, decoded.Alus, decoded.Routes, decoded.Descendants};
            // Each invalid header is checked before any field or storage is replaced.
            int[] truncated = Arrays.copyOf(packet, end - 1);
            equal(-1, decoded.Read(truncated, offset), "truncated frame");
            equal(-1, decoded.Read(packet, -1), "negative frame offset");
            rejected += 2;
            for (int field : new int[]{1, 3, 4, 5, 6, 7, 8, 9, 10}) {
                int[] damaged = packet.clone();
                damaged[offset + field] = -1;
                equal(-1, decoded.Read(damaged, offset), "invalid header " + field);
                rejected++;
            }
            Arrays.fill(packet, 0);
            int[][] retained = {decoded.Indices, decoded.Cells, decoded.Alus, decoded.Routes, decoded.Descendants};
            for (int i = 0; i < lengths.length; i++) {
                if (actual[i] != retained[i]) throw new AssertionError("invalid header replaced storage");
                words(expected[i], retained[i], "detached frame segment " + i);
            }
            equal(n, decoded.Budget, "retained frame budget");
        }
        System.out.println("Detached frame slicing: 1024 frames, " + rejected + " rejected headers");
    }

    public static void main(String[] args) throws Exception {
        checkDetachedFrames();
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        equal(0x52534c56, input.getInt(), "magic");
        equal(1, input.getInt(), "version");
        var workspace = new RedstoneWorkspace();
        int boards = 0, batches = 0, serverTicks = 0, quiet = 0, zero = 0, exhausted = 0, maxDepth = 0, maxActiveDepth = 0, deepQuiet = 0;
        long cells = 0, treeFields = 0, stepsTotal = 0;
        int restored = 0, rejected = 0, wrongTopology = 0;
        while (input.hasRemaining()) {
            int size = input.getInt();
            int[] indices = read(input, input.getInt());
            int[] initial = read(input, indices.length * 8);
            int[] alus = read(input, input.getInt());
            int[] routes = read(input, input.getInt());
            int[] childFrame = read(input, input.getInt());
            int[] channels = read(input, input.getInt());
            if (!workspace.InitializeNestedChips(size, indices, initial, alus, routes, childFrame))
                throw new AssertionError("initial " + boards);
            if (workspace.Checkpoint().length != 0 || workspace.CheckpointMotion().length != 0
                || workspace.CheckpointInventory().length != 0 || workspace.Advance(new int[0], 0).length != 0
                || workspace.SettleBudget(1).length != 0 || workspace.SettleNestedBudget(-1).length != 0)
                throw new AssertionError("incomplete recursive state exposed");
            int[] bad = childFrame.clone();
            bad[bad.length - 1] = Integer.MAX_VALUE;
            if (workspace.InitializeNestedChips(size, indices, initial, alus, routes, bad)
                || !Arrays.equals(initial, workspace.Snapshot()))
                throw new AssertionError("late invalid descendant escaped");
            int count = input.getInt();
            for (int batch = 0; batch < count; batch++) {
                String label = "case " + boards + " batch " + batch;
                if (input.getInt() != 0) {
                    workspace.NewNestedTick();
                    serverTicks++;
                }
                int budget = input.getInt();
                int changes = input.getInt();
                for (int i = 0; i < changes; i++)
                    if (!workspace.SetPortInput(input.getInt(), input.getInt())) throw new AssertionError(label + " input");
                int[] status = workspace.SettleNestedBudget(budget);
                equal(2, status.length, label + " status size");
                int expectedSteps = input.getInt(), expectedQuiet = input.getInt(), expectedClock = input.getInt();
                equal(expectedSteps, status[0], label + " steps");
                equal(expectedQuiet, status[1], label + " quiet");
                equal(expectedQuiet, workspace.NestedQuiet() ? 1 : 0, label + " stored quiet");
                equal(expectedClock, workspace.HasTicked() ? 1 : 0, label + " clock");
                int[] expected = read(input, indices.length * 8);
                words(expected, workspace.Snapshot(), label + " outer cells");
                int[] tree = read(input, input.getInt());
                int[] actualTree = workspace.InspectNestedTree(channels);
                words(tree, actualTree, label + " recursive tree");
                int boardDepth = depth(tree, 0, tree.length, channels.length);
                maxDepth = Math.max(maxDepth, boardDepth);
                maxActiveDepth = Math.max(maxActiveDepth, activeDepth(tree, 0, tree.length, channels.length));
                if (boardDepth == 3 && expectedQuiet == 1) deepQuiet++;
                if (batch % 17 == 4) {
                    if (workspace.InitializeNestedChips(size, indices, initial, alus, routes, bad)
                        || !Arrays.equals(expected, workspace.Snapshot())
                        || !Arrays.equals(tree, workspace.InspectNestedTree(channels)))
                        throw new AssertionError(label + " invalid live replacement");
                }
                if (batch % 7 == 3) {
                    int[] checkpoint = workspace.CheckpointNested();
                    if (checkpoint.length == 0) throw new AssertionError(label + " empty checkpoint");
                    var resumed = new RedstoneWorkspace();
                    if (!resumed.InitializeNestedChips(size, indices, initial, alus, routes, childFrame)
                        || !resumed.RestoreNested(checkpoint))
                        throw new AssertionError(label + " cannot restore identical topology");
                    words(checkpoint, resumed.CheckpointNested(), label + " restored checkpoint");
                    words(expected, resumed.Snapshot(), label + " restored cells");
                    words(tree, resumed.InspectNestedTree(channels), label + " restored tree");
                    int[] truncated = Arrays.copyOf(checkpoint, checkpoint.length - 1);
                    int[] extra = Arrays.copyOf(checkpoint, checkpoint.length + 1);
                    int[] invalid = checkpoint.clone();
                    invalid[invalid.length - 1] = Integer.MAX_VALUE;
                    for (int[] damaged : new int[][]{truncated, extra, invalid}) {
                        if (resumed.RestoreNested(damaged)) throw new AssertionError(label + " accepted corrupted checkpoint");
                        words(checkpoint, resumed.CheckpointNested(), label + " corrupted restore mutated live state");
                        rejected++;
                    }
                    int[] other = routes.clone();
                    for (int route = 0; route < other.length; route += 7) {
                        if (other[route + 1] == 1) {
                            other[route + 3] ^= 0x8000;
                            var different = new RedstoneWorkspace();
                            if (different.InitializeNestedChips(size, indices, initial, alus, other, childFrame)) {
                                int[] previous = different.CheckpointNested();
                                if (different.RestoreNested(checkpoint)) throw new AssertionError(label + " accepted mismatched topology");
                                words(previous, different.CheckpointNested(), label + " changed topology mutated");
                                wrongTopology++;
                            }
                            break;
                        }
                    }
                    workspace = resumed;
                    restored++;
                }
                if (expectedQuiet == 1) quiet++;
                if (budget == 0) zero++;
                if (budget > 0 && expectedSteps == budget && expectedQuiet == 0) exhausted++;
                stepsTotal += expectedSteps;
                cells += expected.length;
                treeFields += tree.length;
                batches++;
            }
            boards++;
        }
        equal(60, boards, "boards");
        equal(3600, batches, "batches");
        equal(3, maxDepth, "actual max nested board depth");
        equal(3, maxActiveDepth, "executed nested board depth");
        if (quiet == 0 || zero == 0 || exhausted == 0 || deepQuiet == 0 || serverTicks == batches || restored == 0 || wrongTopology == 0) throw new AssertionError("missing settle coverage");
        if (!workspace.Initialize(4, new int[]{0}, new int[]{1,0,0,0,0,0,0,0})
            || workspace.InspectNestedTree(new int[]{0}).length != 0 || workspace.SettleNestedBudget(1).length != 0)
            throw new AssertionError("recursive state leaked into static workspace");
        System.out.printf("Recursive checkpoint: %d fresh restores, %d rejected corrupt frames, %d rejected topology changes%n", restored, rejected, wrongTopology);
        System.out.printf("Recursive settle parity: %d boards, %d batches, %d outer steps, %d server ticks, depth %d (active %d), %d quiet (%d deep), %d zero, %d exhausted, %d parent fields, %d recursive tree fields%n",
            boards, batches, stepsTotal, serverTicks, maxDepth, maxActiveDepth, quiet, deepQuiet, zero, exhausted, cells, treeFields);
    }
}
