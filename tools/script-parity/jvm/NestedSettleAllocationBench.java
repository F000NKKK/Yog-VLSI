package vlsi.parity;

import com.sun.management.ThreadMXBean;
import java.lang.management.ManagementFactory;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Local, warmed replay of the exact native nested fixture. No game timing. */
public final class NestedSettleAllocationBench {
    private record Batch(boolean newTick, int budget, int[] changes, int steps, int quiet) {}
    private record Board(int size, int[] indices, int[] cells, int[] alus, int[] routes,
                         int[] children, List<Batch> batches) {}
    private record Measurement(long nanos, long cpuNanos, long bytes, long batches, long checksum) {}

    private static int[] read(ByteBuffer input, int length) {
        int[] words = new int[length];
        for (int i = 0; i < length; i++) words[i] = input.getInt();
        return words;
    }

    private static List<Board> readBoards(Path path) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(path)).order(ByteOrder.LITTLE_ENDIAN);
        if (input.getInt() != 0x52534c56 || input.getInt() != 1)
            throw new IllegalArgumentException("recursive fixture version");
        var boards = new ArrayList<Board>();
        while (input.hasRemaining()) {
            int size = input.getInt();
            int[] indices = read(input, input.getInt());
            int[] cells = read(input, indices.length * 8);
            int[] alus = read(input, input.getInt());
            int[] routes = read(input, input.getInt());
            int[] children = read(input, input.getInt());
            read(input, input.getInt()); // channels used by the full parity oracle
            int count = input.getInt();
            var batches = new ArrayList<Batch>(count);
            for (int i = 0; i < count; i++) {
                boolean tick = input.getInt() != 0;
                int budget = input.getInt();
                int[] changes = read(input, input.getInt() * 2);
                int steps = input.getInt(), quiet = input.getInt();
                input.getInt(); // clock
                input.position(input.position() + indices.length * 8 * Integer.BYTES);
                int tree = input.getInt();
                input.position(input.position() + tree * Integer.BYTES);
                batches.add(new Batch(tick, budget, changes, steps, quiet));
            }
            boards.add(new Board(size, indices, cells, alus, routes, children, batches));
        }
        return boards;
    }

    private static Measurement replay(List<Board> boards, ThreadMXBean meter, long thread) {
        long nanos = 0, cpuNanos = 0, bytes = 0, batches = 0, checksum = 0;
        for (Board board : boards) {
            var workspace = new RedstoneWorkspace();
            if (!workspace.InitializeNestedChips(board.size, board.indices, board.cells,
                    board.alus, board.routes, board.children))
                throw new AssertionError("initial board");
            long allocated = meter.getThreadAllocatedBytes(thread);
            long start = System.nanoTime();
            long cpuStart = meter.getCurrentThreadCpuTime();
            for (int i = 0; i < board.batches.size(); i++) {
                Batch batch = board.batches.get(i);
                if (batch.newTick) workspace.NewNestedTick();
                for (int n = 0; n < batch.changes.length; n += 2)
                    if (!workspace.SetPortInput(batch.changes[n], batch.changes[n + 1]))
                        throw new AssertionError("input");
                int[] result = workspace.SettleNestedBudget(batch.budget);
                if (result.length != 2 || result[0] != batch.steps || result[1] != batch.quiet)
                    throw new AssertionError("settle result");
                checksum += result[0] * 2L + result[1];
                batches++;
            }
            cpuNanos += meter.getCurrentThreadCpuTime() - cpuStart;
            nanos += System.nanoTime() - start;
            bytes += meter.getThreadAllocatedBytes(thread) - allocated;
        }
        return new Measurement(nanos, cpuNanos, bytes, batches, checksum);
    }

    public static void main(String[] args) throws Exception {
        List<Board> boards = readBoards(Path.of(args[0]));
        var meter = (ThreadMXBean) ManagementFactory.getThreadMXBean();
        if (!meter.isThreadAllocatedMemorySupported())
            throw new IllegalStateException("thread allocation counter not supported");
        meter.setThreadAllocatedMemoryEnabled(true);
        if (!meter.isCurrentThreadCpuTimeSupported())
            throw new IllegalStateException("CPU time counter not supported");
        meter.setThreadCpuTimeEnabled(true);
        long thread = Thread.currentThread().threadId();
        long checksum = 0;
        for (int i = 0; i < 30; i++) checksum = replay(boards, meter, thread).checksum;
        for (int i = 0; i < 7; i++) {
            long nanos = 0, cpuNanos = 0, bytes = 0, batches = 0;
            for (int repeat = 0; repeat < 5; repeat++) {
                Measurement m = replay(boards, meter, thread);
                if (m.checksum != checksum) throw new AssertionError("checksum");
                nanos += m.nanos; cpuNanos += m.cpuNanos; bytes += m.bytes; batches += m.batches;
            }
            System.out.printf(Locale.ROOT, "%d,%.3f,%.3f,%.3f,%d,%d%n", i,
                    (double)nanos / batches, (double)cpuNanos / batches, (double)bytes / batches,
                    batches, checksum);
        }
    }
}
