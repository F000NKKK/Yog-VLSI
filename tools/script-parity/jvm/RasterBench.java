package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class RasterBench {
    private static volatile byte[] sink;
    private record Frame(int w, int h, int[] commands, byte[] expected) {}

    private static Frame read(Path root, int size) throws Exception {
        var b = ByteBuffer.wrap(Files.readAllBytes(root.resolve("frame-" + size + ".bin"))).order(ByteOrder.LITTLE_ENDIAN);
        int w = b.getInt(), h = b.getInt(), n = b.getInt();
        if (w != size || h != size || n < 0 || n % 6 != 0 || b.remaining() != n * 4) throw new IllegalArgumentException("fixture");
        int[] commands = new int[n];
        for (int i = 0; i < n; i++) commands[i] = b.getInt();
        byte[] expected = Files.readAllBytes(root.resolve("frame-" + size + ".rgba"));
        if (expected.length != w * h * 4) throw new IllegalArgumentException("RGBA length");
        return new Frame(w, h, commands, expected);
    }
    private static byte[] render(Frame f) {
        // Actual compiler-generated kernel; equivalent full RGBA result, no JNI.
        byte[] rgba = GpuRaster2DScript.GpuRaster2D.Render2D(f.w, f.h, f.commands);
        if (rgba.length != f.w * f.h * 4) throw new IllegalStateException("RGBA length");
        return rgba;
    }
    private static double measure(Frame f, long duration) {
        long n = 0, start = System.nanoTime();
        while (System.nanoTime() - start < duration) {
            sink = render(f); // materialized output escapes; no dead-code elimination
            n++;
        }
        return (double)(System.nanoTime() - start) / n;
    }
    public static void main(String[] args) throws Exception {
        Path directory = Path.of(args[1]);
        for (int size : new int[]{64, 256, 1024}) {
            Frame f = read(directory, size);
            byte[] actual = render(f);
            if (!Arrays.equals(actual, f.expected)) throw new AssertionError("RGBA mismatch at " + size);
            System.out.printf("parity,%d,%d bytes%n", size, actual.length);
            if (args[0].equals("bench")) {
                measure(f, 2_000_000_000L);
                for (int round = 0; round < 3; round++) {
                    System.out.printf(java.util.Locale.ROOT, "jvm,%d,%d,%d,%.3f%n", size, f.commands.length / 6 - 1, round, measure(f, 2_000_000_000L));
                }
            }
        }
    }
}
