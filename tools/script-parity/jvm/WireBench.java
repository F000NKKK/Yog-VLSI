package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.TreeMap;

/** Local microbenchmark, with resident topology and sources from the fixture. */
public final class WireBench {
    private record Graph(int[] sources, int[] offsets, int[] links, int[] expected) {}
    private static volatile int[] sink;

    private static int[] array(ByteBuffer buffer, int length) {
        int[] values = new int[length];
        for (int i = 0; i < length; i++) values[i] = buffer.getInt();
        return values;
    }

    private static double measure(Graph graph) {
        long start = System.nanoTime();
        long count = 0;
        while (System.nanoTime() - start < 2_000_000_000L) {
            sink = WirePropagationScript.WirePropagation.SettleWire(graph.sources, graph.offsets, graph.links);
            count++;
        }
        return (double)(System.nanoTime() - start) / count;
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0])))
            .order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x52495756 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected wire fixture format");
        TreeMap<Integer, Graph> grids = new TreeMap<>();
        while (data.hasRemaining()) {
            int count = data.getInt(), edges = data.getInt();
            Graph graph = new Graph(array(data, count), array(data, count + 1), array(data, edges), array(data, count));
            // The three representative grid sizes contain more than the small stair fixture.
            if (count > 7) grids.put(count, graph);
        }
        if (grids.size() != 3) throw new AssertionError("expected exactly three grid fixtures");
        int[] sizes = {16, 64, 256};
        int index = 0;
        for (var entry : grids.entrySet()) {
            Graph graph = entry.getValue();
            int size = sizes[index++];
            int[] verified = WirePropagationScript.WirePropagation.SettleWire(graph.sources, graph.offsets, graph.links);
            if (!Arrays.equals(verified, graph.expected)) throw new AssertionError("wire mismatch");
            measure(graph);
            for (int round = 0; round < 3; round++)
                System.out.printf(java.util.Locale.ROOT, "jvm-cached,%d,%d,%d,%.3f%n", size, graph.sources.length, round, measure(graph));
        }
    }
}
