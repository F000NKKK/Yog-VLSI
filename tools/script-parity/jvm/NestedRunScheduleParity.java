package vlsi.parity;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.TreeSet;

/** Generated YS service versus independent sorted union using full u32 IDs. */
public final class NestedRunScheduleParity {
    private static long[] stream(long[] seed, int count) {
        long[] result=new long[count];
        for(int i=0;i<count;i++) {
            seed[0]=seed[0]*6364136223846793005L+1;
            result[i]=switch((int)(seed[0]>>>61)) {
                case 0 -> 0;
                case 1 -> Integer.MAX_VALUE;
                case 2 -> 0x80000000L;
                case 3 -> 0xffffffffL;
                default -> seed[0]>>>32;
            };
        }
        Arrays.sort(result);
        return result;
    }

    private static final class Cursor {
        private final long[] source;
        private int index, calls;

        Cursor(long[] source) { this.source=source; }
        long next() {
            if(calls++>source.length) throw new AssertionError("read after exhaustion");
            return index<source.length ? source[index++] : -1;
        }
    }

    public static void main(String[] args) {
        long[] seed={0x7d74ef9a95c32L};
        var schedule=new NestedRunScheduleScript.NestedRunSchedule();
        long emitted=0, digest=0xcbf29ce484222325L;
        for(int n=0;n<8192;n++) {
            long[][] sources={stream(seed,n%17),stream(seed,n%19),stream(seed,n%23)};
            var expected=new TreeSet<Long>();
            for(long[] source:sources) for(long id:source) expected.add(id);
            var a=new Cursor(sources[0]);
            var b=new Cursor(sources[1]);
            var c=new Cursor(sources[2]);
            List<Long> actual=new ArrayList<>();
            schedule.Merge(a::next,b::next,c::next,actual::add);
            if(!actual.equals(new ArrayList<>(expected))) throw new AssertionError("union "+n);
            if(a.calls!=sources[0].length+1 || b.calls!=sources[1].length+1 || c.calls!=sources[2].length+1)
                throw new AssertionError("consumption "+n);
            emitted+=actual.size();
            for(long id:actual) digest=(digest^id)*1099511628211L;
        }
        System.out.println("PASS: 8192 sorted unions, "+emitted+" unique IDs, exact source consumption, digest "+Long.toUnsignedString(digest,16));
    }
}
