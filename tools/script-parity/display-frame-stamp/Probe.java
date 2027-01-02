import vlsi.parity.DisplayFrameStampScript.DisplayFrameStamp;

/** Independent oracle for display packet identity, including unsigned counters. */
public class Probe {
    static void check(boolean value, String name) {
        if (!value) {
            throw new AssertionError(name);
        }
    }

    public static void main(String[] args) {
        long[] instances = {0, 1, 2, Long.MIN_VALUE, -1L};
        long[] versions = {0, 1, Long.MIN_VALUE, -1L};
        int[] sizes = {0, 1, 8, 1024, 65535};
        int checked = 0;
        for (long i : instances) {
            for (long v : versions) {
                for (int s : sizes) {
                    for (int f = 0; f < 4; f++) {
                        var stamp = new DisplayFrameStamp(i, v, s, f);
                        check(stamp.IsRemoval() == (s == 0), "removal");
                        check(stamp.Accepts(null, null), "empty");
                        for (long oi : instances) {
                            check(stamp.Accepts(null, oi) == (Long.compareUnsigned(oi, i) < 0), "tombstone");
                            for (long ov : versions) {
                                for (int os : sizes) {
                                    for (int of = 0; of < 4; of++) {
                                        var prev = new DisplayFrameStamp(oi, ov, os, of);
                                        check(stamp.Accepts(prev, null) == (Long.compareUnsigned(oi, i) <= 0), "incarnation");
                                        check(stamp.IsStale(prev) == (oi == i && Long.compareUnsigned(ov, v) > 0), "version");
                                        check(stamp.Matches(prev) == (oi == i && ov == v && os == s && of == f), "stamp");
                                        for (long removed : instances) {
                                            check(stamp.Accepts(prev, removed) ==
                                                (Long.compareUnsigned(oi, i) <= 0 &&
                                                    Long.compareUnsigned(removed, i) < 0), "both");
                                            checked++;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        check(checked == 800000, "count");
        System.out.println("PASS " + checked + " actual JVM frame stamp combinations");
    }
}
