package vlsi.parity;

import com.sun.management.ThreadMXBean;
import java.lang.management.ManagementFactory;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Locale;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Resident typed requests only; excludes JNI, parsing and initial construction. */
public final class ResidentSettleBench {
    private static volatile Object sink;
    private record Frame(int budget, int[] updates, int[] expected) {}
    private record Case(int count, int size, boolean ticked, int[] indices, int[] initial, Frame[] frames) {}
    private record Sample(double nanos, double bytes) {}

    private static int[] read(ByteBuffer input, int count) {
        int[] values = new int[count];
        for (int i = 0; i < count; i++) values[i] = input.getInt();
        return values;
    }

    private static Case readCase(ByteBuffer input) {
        int count = input.getInt(), size = input.getInt();
        boolean ticked = input.getInt() != 0;
        int iterations = input.getInt();
        int[] indices = read(input, count), initial = read(input, count * 8);
        var frames = new ArrayList<Frame>();
        for (int i = 0; i < iterations; i++) {
            int budget = input.getInt();
            int[] updates = read(input, input.getInt() * 2);
            int[] expected = read(input, input.getInt());
            input.position(input.position() + count * 8 * Integer.BYTES);
            frames.add(new Frame(budget, updates, expected));
        }
        return new Case(count, size, ticked, indices, initial, frames.toArray(Frame[]::new));
    }

    private static void initialize(RedstoneWorkspace vm, Case entry) {
        if (!vm.Initialize(entry.size(), entry.indices(), entry.initial()))
            throw new AssertionError("initialization failed");
        vm.ResumeClock(entry.ticked());
    }

    private static void validate(Case entry) {
        var vm = new RedstoneWorkspace();
        initialize(vm, entry);
        for (Frame frame : entry.frames()) {
            if (!Arrays.equals(frame.expected(), vm.Advance(frame.updates(), frame.budget())))
                throw new AssertionError("typed resident projection differs from native");
        }
    }

    private static Sample measure(Case entry, ThreadMXBean bean) {
        long thread = Thread.currentThread().threadId();
        long wall = System.nanoTime(), elapsed = 0, bytes = 0, count = 0;
        while (System.nanoTime() - wall < 400_000_000L) {
            var vm = new RedstoneWorkspace();
            initialize(vm, entry);
            long allocated = bean.getThreadAllocatedBytes(thread);
            long start = System.nanoTime();
            for (Frame frame : entry.frames()) sink = vm.Advance(frame.updates(), frame.budget());
            elapsed += System.nanoTime() - start;
            bytes += bean.getThreadAllocatedBytes(thread) - allocated;
            count += entry.frames().length;
            sink = vm;
        }
        return new Sample((double) elapsed / count, (double) bytes / count);
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x53455256 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected resident fixture");
        if (!(ManagementFactory.getThreadMXBean() instanceof ThreadMXBean bean) || !bean.isThreadAllocatedMemorySupported())
            throw new UnsupportedOperationException("allocation counter unavailable");
        if (!bean.isThreadAllocatedMemoryEnabled()) bean.setThreadAllocatedMemoryEnabled(true);
        // Same initial three representative scenarios as the native timing.
        for (int i = 0; i < 3; i++) {
            Case entry = readCase(data);
            validate(entry);
            measure(entry, bean);
            for (int round = 0; round < 3; round++) {
                Sample sample = measure(entry, bean);
                System.out.printf(Locale.ROOT, "jvm-resident,%d,%d,%d,%d,%.3f,%.3f%n",
                    entry.size(), entry.count(), entry.frames().length, round, sample.nanos(), sample.bytes());
            }
        }
    }
}
