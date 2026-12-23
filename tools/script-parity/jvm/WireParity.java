package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import vlsi.parity.WirePropagationScript.WirePropagation;

/** Validate every wire using inputs and expected levels from the actual Rust VM. */
public final class WireParity {
    record Graph(int[] sources, int[] offsets, int[] links, int[] expected) {}

    private static int[] array(ByteBuffer buffer, int length) {
        int[] values = new int[length];
        for (int i = 0; i < length; i++) values[i] = buffer.getInt();
        return values;
    }

    static List<Graph> read(Path file) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(file)).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x52495756 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected wire fixture format");
        List<Graph> graphs = new ArrayList<>();
        while (data.hasRemaining()) {
            int count = data.getInt(), edges = data.getInt();
            graphs.add(new Graph(array(data, count), array(data, count + 1), array(data, edges), array(data, count)));
        }
        return graphs;
    }

    private static void require(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    private static void levels(int[] expected, int[] actual, String label) {
        require(Arrays.equals(expected, actual), label + ", differing wire " + Arrays.mismatch(expected, actual));
    }

    private static void checkOwnership() {
        var first = new WirePropagation.WireWorkspace();
        var second = new WirePropagation.WireWorkspace();
        int[] offsets = {0, 1, 2, 2}, links = {1, 2};
        require(first.ReplaceTopology(offsets, links), "valid topology");
        require(second.ReplaceTopology(offsets, links), "independent topology");
        // Both workspaces took ownership of their own topology copies.
        offsets[1] = 0;
        links[0] = 0;
        int[] sources = {15, 0, 0};
        require(first.Settle(sources), "valid sources");
        sources[0] = 0;
        levels(new int[]{15, 14, 13}, first.Snapshot(), "owned graph and levels");
        require(second.Settle(sources), "second settles independently");
        levels(new int[]{0, 0, 0}, second.Snapshot(), "independent power");
        int[] external = first.Snapshot();
        external[0] = 0;
        require(first.Level(0) == 15, "snapshot cannot change workspace");
        require(!first.Settle(new int[]{2}), "invalid source length");
        require(!first.Settle(new int[]{0, 0, 16}), "invalid source level");
        require(!first.ReplaceTopology(new int[]{0, 1}, new int[]{2}), "invalid graph");
        levels(new int[]{15, 14, 13}, first.Snapshot(), "reject without mutation");
        require(first.ReplaceTopology(new int[]{0, 0}, new int[]{}), "replace topology");
        levels(new int[]{0}, first.Snapshot(), "new graph resets levels");
        require(first.Settle(new int[]{5}), "replacement source");
        require(first.Level(0) == 5, "replacement result");
        require(first.ReplaceTopology(new int[]{0}, new int[]{}), "empty graph");
        require(first.Settle(new int[]{}), "empty sources");
        levels(new int[]{}, first.Snapshot(), "empty result");
    }

    private static void checkRepeatedSources() {
        var random = new java.util.Random(0x49a8c231L);
        var workspace = new WirePropagation.WireWorkspace();
        for (int graph = 0; graph < 16; graph++) {
            int count = 1 + random.nextInt(80);
            int[] offsets = new int[count + 1];
            int[] links = new int[count * 4];
            for (int node = 0; node < count; node++) {
                offsets[node] = node * 4;
                for (int edge = 0; edge < 4; edge++) links[node * 4 + edge] = random.nextInt(count);
            }
            offsets[count] = links.length;
            require(workspace.ReplaceTopology(offsets, links), "seeded graph");
            int[] sources = new int[count];
            for (int tick = 0; tick < 16; tick++) {
                for (int node = 0; node < count; node++) sources[node] = random.nextInt(16);
                require(workspace.Settle(sources), "seeded source levels");
                levels(WirePropagation.SettleWire(sources, offsets, links), workspace.Snapshot(), "seeded tick");
            }
        }
    }

    public static void main(String[] args) throws Exception {
        checkOwnership();
        checkRepeatedSources();
        int cases = 0, replacements = 0;
        long wires = 0;
        var workspace = new WirePropagation.WireWorkspace();
        Graph previous = null;
        for (Graph graph : read(Path.of(args[0]))) {
            levels(graph.expected, WirePropagation.SettleWire(graph.sources, graph.offsets, graph.links), "allocating snapshot " + cases);
            if (previous == null || !Arrays.equals(previous.offsets, graph.offsets) || !Arrays.equals(previous.links, graph.links)) {
                require(workspace.ReplaceTopology(graph.offsets, graph.links), "native graph");
                replacements++;
            }
            require(workspace.Settle(graph.sources), "native sources");
            levels(graph.expected, workspace.Snapshot(), "resident snapshot " + cases);
            cases++;
            wires += graph.sources.length;
            previous = graph;
        }
        System.out.printf("%d native snapshots, %d wire levels: exact JVM match (allocating + resident, %d topology replacements); ownership and 256 repeated-source checks passed%n", cases, wires, replacements);
    }
}
