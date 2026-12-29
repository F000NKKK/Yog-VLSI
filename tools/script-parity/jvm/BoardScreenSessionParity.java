package vlsi.parity;

import java.util.Objects;

public final class BoardScreenSessionParity {
    public static void main(String[] args) {
        var actual = new BoardScreenSessionScript.BoardScreenSession();
        long generation = 0;
        boolean active = false;
        long state = 0x1234_5678_9abc_def0L;
        long[] boundaries = {0, 1, -2, -1, Long.MIN_VALUE, Long.MAX_VALUE};
        long comparisons = 0;
        for (int i = 0; i < 65536; i++) {
            state = state * 6364136223846793005L + 1442695040888963407L;
            long id = i % 3 == 0 ? boundaries[(i / 3) % boundaries.length] : state;
            switch ((int)(state >>> 60) % 4) {
                case 0 -> { generation++; active = true; if (actual.Open() != generation) throw new AssertionError("generation"); }
                case 1 -> { generation = id; active = true; actual.Watch(id); }
                case 2 -> { if (!Objects.equals(actual.Close(), active ? Long.valueOf(generation) : null)) throw new AssertionError("close"); active = false; }
                default -> {}
            }
            if (actual.IsOpen() != active || !Objects.equals(actual.Current(), active ? Long.valueOf(generation) : null)) throw new AssertionError("current session");
            for (long candidate : new long[]{generation, generation + 1, id, 0, -1}) {
                boolean matches = active && generation == candidate;
                if (actual.Matches(candidate) != matches) throw new AssertionError("match");
                for (boolean choice : new boolean[]{false, true}) {
                    int[] reads = {0};
                    if (actual.Accept(candidate, () -> { reads[0]++; return choice; }) != (matches && choice) || reads[0] != (matches ? 1 : 0)) throw new AssertionError("acceptance and laziness");
                    reads[0] = 0;
                    if (!Objects.equals(actual.Frame(() -> { reads[0]++; return choice; }), active && !choice ? Long.valueOf(generation) : null) || reads[0] != (active ? 1 : 0)) throw new AssertionError("frame and laziness");
                    comparisons += 2;
                }
            }
        }
        actual.Watch(-1L);
        if (actual.Open() != 0L || !Objects.equals(actual.Current(), 0L) || !Objects.equals(actual.Close(), 0L)) throw new AssertionError("explicit unsigned wrap");
        if (comparisons != 1_310_720) throw new AssertionError("incomplete matrix");
        System.out.println("BoardScreenSession parity: " + comparisons + " lazy decisions and 65536 state transitions");
    }
}
