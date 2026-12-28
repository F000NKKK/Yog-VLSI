package vlsi.parity;

import java.util.ArrayList;
import java.util.Arrays;

/** Actual SimulationBatch from authored YS, not a rewritten Java service. */
public final class SimulationBatchParity {
    private static void check(boolean condition, String detail) {
        if (!condition) throw new AssertionError(detail);
    }

    private static void verify(int[] words, long budget, boolean tick) {
        var batch = new SimulationBatchScript.SimulationBatch(words, budget, tick);
        check(batch.WordCount() == words.length && batch.Budget() == budget && batch.NewTick() == tick,
                "frame data");
        var events = new ArrayList<String>();
        int[] reply = {(int)budget, 1};
        int[] result = batch.Apply(
                () -> events.add("begin"),
                (index, power) -> events.add(index + ":" + power),
                wanted -> {
                    check(wanted == budget, "unsigned step budget");
                    events.add("settle");
                    return reply;
                });
        var expected = new ArrayList<String>();
        if (tick) expected.add("begin");
        for (int i=0; i+1<words.length; i+=2) expected.add(words[i]+":"+words[i+1]);
        expected.add("settle");
        check(events.equals(expected), "native action order: " + events);
        check(result == reply, "reply ownership");
    }

    public static void main(String[] args) {
        for (boolean tick : new boolean[]{false, true}) {
            for (long budget : new long[]{0, 1, 0x80000000L, 0xffffffffL}) {
                for (int i=0; i<=7; i++) {
                    verify(Arrays.copyOf(new int[]{Integer.MIN_VALUE,255,-1,16,3,0,99},i), budget,tick);
                }
            }
        }
        var random = new java.util.Random(0x137a);
        for (int run=0;run<2048;run++) {
            int[] words=new int[random.nextInt(129)];
            for(int i=0;i<words.length;i++) words[i]=random.nextInt();
            verify(words,Integer.toUnsignedLong(random.nextInt()),random.nextBoolean());
        }
        System.out.println("PASS: 2104 actual JVM batch frames, order and unchanged reply identity");
    }
}
