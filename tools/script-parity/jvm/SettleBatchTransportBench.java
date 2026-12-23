package vlsi.parity;

import com.sun.management.ThreadMXBean;
import dev.yog.api.YogBus;
import java.lang.management.ManagementFactory;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.Locale;
import vlsi.parity.RedstoneSimulationServiceScript.RedstoneSimulationService;
import vlsi.parity.RedstoneSimulationServiceScript.RedstoneSimulationService.SimulateRequest;

/** Measures the typed JVM boundary separately from the simulation (no JNI). */
public final class SettleBatchTransportBench {
    private static volatile Object sink;
    private record Case(SimulateRequest request, int[] expected) {}
    private record Sample(double nanos, double bytes) {}

    private static int[] read(ByteBuffer input, int count) {
        int[] values = new int[count];
        for (int i = 0; i < count; i++) values[i] = input.getInt();
        return values;
    }

    private static int[] simulate(SimulateRequest request) {
        return RedstoneSimulationService.Simulate(request.size(), request.indices(),
            request.state(), request.hasTicked(), request.budget());
    }

    private static byte[] framed(byte[] request) {
        return YogBus.bytes(simulate(YogBus.fromBytes(request, SimulateRequest.class)));
    }

    private static Sample measure(Case entry, byte[] request, boolean frame, ThreadMXBean bean) {
        long thread = Thread.currentThread().threadId();
        long allocated = bean.getThreadAllocatedBytes(thread);
        long start = System.nanoTime(), count = 0;
        while (System.nanoTime() - start < 400_000_000L) {
            sink = frame ? framed(request) : simulate(entry.request());
            count++;
        }
        return new Sample((double)(System.nanoTime() - start) / count,
            (double)(bean.getThreadAllocatedBytes(thread) - allocated) / count);
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x54414256 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected batch fixture");
        var cases = new LinkedHashMap<String, Case>();
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt();
            boolean ticked = data.getInt() != 0;
            int budget = data.getInt();
            var request = new SimulateRequest(size, read(data, count), read(data, count * 8), ticked, budget);
            int[] expected = read(data, count * 8 + 2);
            if (count > 0 && budget == 8) cases.putIfAbsent(size + ":" + count, new Case(request, expected));
        }
        if (!(ManagementFactory.getThreadMXBean() instanceof ThreadMXBean bean) || !bean.isThreadAllocatedMemorySupported())
            throw new UnsupportedOperationException("allocation counter unavailable");
        if (!bean.isThreadAllocatedMemoryEnabled()) bean.setThreadAllocatedMemoryEnabled(true);
        for (Case entry : cases.values()) {
            byte[] request = YogBus.bytes(entry.request());
            if (!Arrays.equals(entry.expected(), simulate(entry.request()))
                || !Arrays.equals(entry.expected(), YogBus.fromBytes(framed(request), int[].class)))
                throw new AssertionError("typed boundary differs from the native reference");
            measure(entry, request, false, bean);
            measure(entry, request, true, bean);
            for (int round = 0; round < 3; round++) {
                boolean frameFirst = round % 2 != 0;
                Sample first = measure(entry, request, frameFirst, bean);
                Sample second = measure(entry, request, !frameFirst, bean);
                Sample direct = frameFirst ? second : first;
                Sample framed = frameFirst ? first : second;
                System.out.printf(Locale.ROOT, "%d,%d,%d,%d,%d,%.3f,%.3f,%.3f,%.3f%n",
                    entry.request().size(), entry.request().indices().length, entry.request().budget(),
                    entry.expected()[0], round, direct.nanos(), framed.nanos(), direct.bytes(), framed.bytes());
            }
        }
    }
}
