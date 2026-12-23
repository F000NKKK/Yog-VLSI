package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.RedstoneSimulationServiceScript.RedstoneSimulationService;

public final class SettleBatchParity {
    private static int[] read(ByteBuffer input, int count) {
        int[] values = new int[count];
        for (int i = 0; i < count; i++) values[i] = input.getInt();
        return values;
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x54414256 || data.getInt() != 1) throw new IllegalArgumentException("unexpected batch fixture");
        int cases = 0, steps = 0;
        long fields = 0;
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt();
            boolean hasTicked = data.getInt() != 0;
            int budget = data.getInt();
            int[] indices = read(data, count);
            int[] before = read(data, count * 8);
            int[] actual = RedstoneSimulationService.Simulate(size, indices, before, hasTicked, budget);
            int[] expected = read(data, count * 8 + 2);
            if (actual.length != expected.length) throw new AssertionError("reply length, case " + cases);
            for (int i = 0; i < expected.length; i++) {
                if (actual[i] != expected[i]) throw new AssertionError("case " + cases + ", field " + i +
                    ": expected " + expected[i] + ", got " + actual[i]);
            }
            steps += actual[0];
            fields += actual.length;
            cases++;
        }
        if (RedstoneSimulationService.Simulate(4, new int[]{0}, new int[]{18,0,0,0,0,0,0,0}, false, 1).length != 0)
            throw new AssertionError("unsupported piston accepted");
        System.out.printf("%d bounded native/JVM batches, %d ticks, %d exact result fields%n", cases, steps, fields);
    }
}
