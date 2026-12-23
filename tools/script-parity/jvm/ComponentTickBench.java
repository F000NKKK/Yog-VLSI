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

/** Full independent static tick with periodic identical port updates. */
public final class ComponentTickBench {
    private static volatile ComponentTickParity.State sink;
    private record Case(int size, ComponentTickParity.State state) {}
    private record Sample(double nanos, double bytes) {}

    private static int portPower(long tick, int port) {
        long phase = (tick + port * 3L) % 16;
        if (phase == 0 || phase >= 12 && phase <= 14) return 15;
        return phase >= 5 && phase <= 8 ? 11 : 0;
    }

    private static Sample measure(ComponentTickParity.State vm, long[] tick, int[] ports, ThreadMXBean bean) {
        long id = Thread.currentThread().threadId();
        long allocated = bean.getThreadAllocatedBytes(id);
        long start = System.nanoTime(), count = 0;
        while (System.nanoTime() - start < 2_000_000_000L) {
            for (int port = 0; port < ports.length; port++) vm.setPortInput(ports[port], portPower(tick[0], port));
            vm.tick();
            tick[0]++;
            sink = vm;
            count++;
        }
        return new Sample((double)(System.nanoTime() - start) / count,
            (double)(bean.getThreadAllocatedBytes(id) - allocated) / count);
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x4b495456 || data.getInt() != 1) throw new IllegalArgumentException("unexpected tick fixture");
        List<Case> cases = new ArrayList<>();
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt(), steps = data.getInt();
            cases.add(new Case(size, new ComponentTickParity.State(data, size, count)));
            // Skip the native reference trace; decoding is outside measurement.
            for (int t = 0; t < steps; t++) {
                int events = data.getInt();
                data.position(data.position() + events * 8 + count * 32);
            }
        }
        if (!(ManagementFactory.getThreadMXBean() instanceof ThreadMXBean bean) || !bean.isThreadAllocatedMemorySupported())
            throw new UnsupportedOperationException("allocation counter unavailable");
        if (!bean.isThreadAllocatedMemoryEnabled()) bean.setThreadAllocatedMemoryEnabled(true);
        for (Case entry : cases) {
            var vm = entry.state;
            int[] ports = java.util.stream.IntStream.range(0, vm.codes.length).filter(i -> vm.codes[i] == 23).toArray();
            long[] tick = {0};
            measure(vm, tick, ports, bean);
            for (int round = 0; round < 3; round++) {
                Sample sample = measure(vm, tick, ports, bean);
                System.out.printf(Locale.ROOT, "jvm-tick,%d,%d,%d,%.3f,%.3f%n", entry.size, vm.codes.length, round, sample.nanos, sample.bytes);
            }
        }
    }
}
