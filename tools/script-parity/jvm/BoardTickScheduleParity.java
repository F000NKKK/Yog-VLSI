package vlsi.parity;

/** Verify the generated JVM scheduler against the original rotating order. */
public final class BoardTickScheduleParity {
    public static void main(String[] args) {
        BoardTickScheduleScript.BoardTickSchedule schedule =
            new BoardTickScheduleScript.BoardTickSchedule();
        long visits = 0;
        long[] ticks = {0, 1, 3, 4, 9, 10, 11, 127, 128, Long.MIN_VALUE, -1};
        long[][] clocks = {{0, 0}, {0, 123_457}, {9_999_999, 13}, {Long.MAX_VALUE, 0}};
        for (long tick : ticks) {
            if (schedule.SyncDue(tick) != (Long.remainderUnsigned(tick, 10) == 0)
                    || schedule.SendDue(tick) != (Long.remainderUnsigned(tick, 4) == 0)) {
                throw new AssertionError("sync/send cadence: " + Long.toUnsignedString(tick));
            }
            for (int count = 0; count <= 128; count++) {
                final int size = count;
                long first = Long.remainderUnsigned(tick, Math.max(1, count));
                for (long[] clock : clocks) {
                    int[] reads = {0};
                    int[] seen = {0};
                    schedule.Run(tick, count,
                        () -> clock[0] + clock[1] * reads[0]++,
                        (index, share) -> {
                            int ordinal = seen[0]++;
                            long spent = clock[0] + clock[1] * ordinal;
                            long remaining = spent >= 10_000_000L ? 0 : 10_000_000L - spent;
                            if (reads[0] != ordinal + 1 || index != (first + ordinal) % size
                                    || share != remaining / (size - ordinal)) {
                                throw new AssertionError("order/budget mismatch: " + tick + "/" + size);
                            }
                        });
                    if (reads[0] != size || seen[0] != size) {
                        throw new AssertionError("wrong number of callbacks");
                    }
                    visits += size;
                }
            }
        }
        if (visits != 363_264) throw new AssertionError("incomplete matrix");
        System.out.println("BoardTickSchedule parity: " + visits + " ordered visits and clock reads");
    }
}
