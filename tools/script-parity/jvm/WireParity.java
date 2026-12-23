package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

/** Validate every wire using inputs and expected levels from the actual Rust VM. */
public final class WireParity {
    private static int[] array(ByteBuffer buffer, int length) {
        int[] values = new int[length];
        for (int i = 0; i < length; i++) values[i] = buffer.getInt();
        return values;
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0])))
            .order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x52495756 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected wire fixture format");
        int cases = 0;
        long wires = 0;
        while (data.hasRemaining()) {
            int count = data.getInt();
            int edges = data.getInt();
            int[] sources = array(data, count);
            int[] offsets = array(data, count + 1);
            int[] links = array(data, edges);
            int[] expected = array(data, count);
            int[] actual = WirePropagationScript.WirePropagation.SettleWire(sources, offsets, links);
            if (!Arrays.equals(expected, actual))
                throw new AssertionError("snapshot " + cases + ", differing wire " + Arrays.mismatch(expected, actual));
            cases++;
            wires += count;
        }
        System.out.printf("%d native snapshots, %d wire levels: exact JVM match%n", cases, wires);
    }
}
