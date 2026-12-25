package vlsi.parity;

import com.sun.management.ThreadMXBean;
import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Locale;
import java.util.concurrent.*;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;
import vlsi.parity.ResidentSessionsScript.ResidentSessions;

/** Measures actual resident request wall time, excluding JVM startup and setup. */
public final class ResidentConcurrencyBench {
    private static final int SIZE = 16;
    private static final int REQUESTS = 8192;
    private static final int[] ON = {0, 15}, OFF = {0, 0};
    private record Board(int[] indices, int[] state) {}
    private record Result(double nanos, double bytes) {}

    private static Board board(int cells) {
        int[] indices = new int[cells], state = new int[cells * 8];
        for (int i = 0; i < cells; i++) {
            indices[i] = i;
            state[i * 8] = 3;
        }
        state[0] = 23;
        state[(cells - 1) * 8] = 279;
        return new Board(indices, state);
    }

    private static int[] reference(Board board) {
        var vm = new RedstoneWorkspace();
        if (!vm.Initialize(SIZE, board.indices(), board.state())) throw new AssertionError("reference board");
        for (int i = 0; i < REQUESTS; i++) {
            int[] reply = vm.Advance((i & 1) == 0 ? ON : OFF, 1);
            if (reply.length != 4) throw new AssertionError("reference projection");
        }
        return vm.Checkpoint();
    }

    private static Result measure(Board board, int threads, int[] expected, ExecutorService pool, ThreadMXBean bean) throws Exception {
        var sessions = new ResidentSessions("bench");
        var ready = new CountDownLatch(threads);
        var go = new CountDownLatch(1);
        var jobs = new ArrayList<Future<Long>>();
        for (int i = 0; i < threads; i++) {
            String owner = "owner-" + i;
            if (!"bench".equals(sessions.Open(owner, "token", SIZE, board.indices(), board.state(), false)))
                throw new AssertionError("resident board");
            jobs.add(pool.submit(() -> {
                long thread = Thread.currentThread().getId();
                ready.countDown();
                go.await();
                long allocated = bean.getThreadAllocatedBytes(thread);
                for (int n = 0; n < REQUESTS; n++) {
                    int[] reply = sessions.Advance(owner, "token", "bench", (n & 1) == 0 ? ON : OFF, 1);
                    if (reply.length != 4) throw new AssertionError("request rejected");
                }
                return bean.getThreadAllocatedBytes(thread) - allocated;
            }));
        }
        if (!ready.await(10, TimeUnit.SECONDS)) throw new AssertionError("workers not ready");
        long start = System.nanoTime();
        go.countDown();
        long bytes = 0;
        for (var job : jobs) bytes += job.get(30, TimeUnit.SECONDS);
        long elapsed = System.nanoTime() - start;
        for (int i = 0; i < threads; i++) {
            String owner = "owner-" + i;
            if (!Arrays.equals(expected, sessions.Snapshot(owner, "token", "bench")))
                throw new AssertionError("parallel state diverged from sequential reference");
            if (!sessions.Close(owner, "token")) throw new AssertionError("close");
        }
        return new Result((double) elapsed / (threads * REQUESTS), (double) bytes / (threads * REQUESTS));
    }

    public static void main(String[] args) throws Exception {
        if (!(ManagementFactory.getThreadMXBean() instanceof ThreadMXBean bean) || !bean.isThreadAllocatedMemorySupported())
            throw new AssertionError("allocation measurement unavailable");
        bean.setThreadAllocatedMemoryEnabled(true);
        var pool = Executors.newFixedThreadPool(2);
        try {
            for (int cells : new int[]{3, 256}) {
                Board board = board(cells);
                int[] expected = reference(board);
                for (int i = 0; i < 4; i++) measure(board, 2, expected, pool, bean);
                for (int threads : new int[]{1, 2}) {
                    double[] nanos = new double[9], bytes = new double[9];
                    for (int i = 0; i < nanos.length; i++) {
                        Result result = measure(board, threads, expected, pool, bean);
                        nanos[i] = result.nanos();
                        bytes[i] = result.bytes();
                    }
                    Arrays.sort(nanos);
                    Arrays.sort(bytes);
                    System.out.printf(Locale.ROOT, "cells=%d workers=%d median=%.3f ns/request, %.3f B/request%n",
                        cells, threads, nanos[4], bytes[4]);
                }
            }
        } finally {
            pool.shutdownNow();
        }
    }
}
