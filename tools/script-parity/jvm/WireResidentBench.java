package vlsi.parity;

import com.sun.management.ThreadMXBean;
import java.lang.management.ManagementFactory;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Locale;
import java.util.TreeMap;
import vlsi.parity.WirePropagationScript.WirePropagation;
import vlsi.parity.WirePropagationScript.WireWorkspace;

/** Compare equivalent JVM entry points and measure thread allocation, not estimates. */
public final class WireResidentBench {
    private static volatile int[] arraySink;
    private static volatile int levelSink;
    private static final long SAMPLE_NS = 2_000_000_000L;
    private record Sample(double nanos, double bytes) {}

    private static Sample measure(WireParity.Graph graph, WireWorkspace workspace, ThreadMXBean thread) {
        long threadId = Thread.currentThread().threadId();
        long allocated = thread.getThreadAllocatedBytes(threadId);
        long start = System.nanoTime(), count = 0;
        while (System.nanoTime() - start < SAMPLE_NS) {
            if (workspace == null) {
                arraySink = WirePropagation.SettleWire(graph.sources(), graph.offsets(), graph.links());
                levelSink = arraySink[graph.sources().length - 1];
            } else {
                if (!workspace.Settle(graph.sources())) throw new AssertionError("invalid resident source");
                levelSink = workspace.Level(graph.sources().length - 1);
            }
            count++;
        }
        long time = System.nanoTime() - start;
        long bytes = thread.getThreadAllocatedBytes(threadId) - allocated;
        return new Sample((double)time / count, (double)bytes / count);
    }

    private static void emit(String variant, int count, int round, Sample sample) {
        System.out.printf(Locale.ROOT, "%s,%d,%d,%.3f,%.3f%n", variant, count, round, sample.nanos, sample.bytes);
    }

    public static void main(String[] args) throws Exception {
        if (!(ManagementFactory.getThreadMXBean() instanceof ThreadMXBean thread) || !thread.isThreadAllocatedMemorySupported())
            throw new UnsupportedOperationException("thread allocation counters unavailable");
        if (!thread.isThreadAllocatedMemoryEnabled()) thread.setThreadAllocatedMemoryEnabled(true);
        TreeMap<Integer, WireParity.Graph> grids = new TreeMap<>();
        for (var graph : WireParity.read(Path.of(args[0]))) {
            if (graph.sources().length > 7) grids.put(graph.sources().length, graph);
        }
        if (grids.size() != 3) throw new AssertionError("expected three grid fixtures");
        for (var record : grids.entrySet()) {
            var graph = record.getValue();
            var workspace = new WireWorkspace();
            if (!workspace.ReplaceTopology(graph.offsets(), graph.links()) || !workspace.Settle(graph.sources())
                || !Arrays.equals(workspace.Snapshot(), graph.expected())) throw new AssertionError("resident mismatch");
            measure(graph, null, thread);
            measure(graph, workspace, thread);
            for (int round = 0; round < 3; round++) {
                if (round % 2 == 0) {
                    emit("allocating", record.getKey(), round, measure(graph, null, thread));
                    emit("resident", record.getKey(), round, measure(graph, workspace, thread));
                } else {
                    emit("resident", record.getKey(), round, measure(graph, workspace, thread));
                    emit("allocating", record.getKey(), round, measure(graph, null, thread));
                }
            }
        }
    }
}
