import vlsi.parity.DisplayFrameStampScript.DisplayFrameStamp;
import vlsi.parity.DisplayPlaybackScript.DisplayPlayback;
import dev.yog.bus.YogTypes.BlockPos;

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
        playback();
    }

    static float seconds(long nanos) {
        return (float)(nanos / 1e9);
    }

    static void playback() {
        final long ms = 1_000_000L;
        int checked = 0;
        for (long created : new long[]{0, 1, Long.MIN_VALUE, -1L-4_000*ms}) {
            for (long age : new long[]{0, 1, 20, 1L << 24, Long.MIN_VALUE, -1L}) {
                float ageAsFloat = new java.math.BigInteger(Long.toUnsignedString(age)).floatValue();
                for (boolean spins : new boolean[]{false, true}) {
                    for (float aspect : new float[]{1, 16f/9f, 9f/16f}) {
                        var frame = new DisplayPlayback(created, age, spins);
                        long heard = created;
                        Long drawn = null;
                        for (long delta : new long[]{0, 1, 32*ms, 33*ms-1, 33*ms, 33*ms+1,
                                66*ms, 999*ms, 1000*ms, 1033*ms, 2999*ms, 3000*ms, 3999*ms, 4000*ms}) {
                            long now = created + delta;
                            if (delta == 1000*ms) {
                                frame.Heard(now);
                                heard = now;
                            }
                            boolean redraw = drawn == null || spins && now-drawn >= 33*ms;
                            check(frame.NeedsRedraw(now) == redraw, "redraw");
                            check(frame.Elapsed(now) == delta, "elapsed");
                            check(frame.IsExpired(now) == (now-heard >= 3000*ms), "expiry");
                            int[] calls = {0, 0, 0};
                            frame.Refresh(now, 20f, elapsed -> {
                                calls[0]++;
                                check(elapsed == delta, "clock callback");
                                return seconds(elapsed);
                            }, ticks -> {
                                calls[1]++;
                                check(Float.floatToRawIntBits(ticks) ==
                                    Float.floatToRawIntBits(ageAsFloat + seconds(delta)*20f), "animation age");
                                return aspect;
                            });
                            check(calls[0] == (redraw ? 1 : 0) && calls[1] == (redraw ? 1 : 0),
                                "no stale callbacks");
                            if (redraw) drawn = now;
                            var surface = frame.Surface(new BlockPos(1, 2, 3), "east", 8f);
                            surface.Draw((origin, right, up) -> {
                                calls[2]++;
                                check(origin.X == 2.01f && origin.Y == 2f && origin.Z == 4f, "origin");
                                check(right.X == 0f && right.Y == 0f && right.Z == -8f, "right");
                                check(up.X == 0f && up.Y == 8f/aspect && up.Z == 0f, "aspect");
                            });
                            check(calls[2] == 1, "draw count");
                            checked++;
                        }
                    }
                }
            }
        }
        check(checked == 2016, "playback count");
        System.out.println("PASS " + checked + " actual JVM playback steps");
    }
}
