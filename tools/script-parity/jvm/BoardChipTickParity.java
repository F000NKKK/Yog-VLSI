package vlsi.parity;

public final class BoardChipTickParity {
    public static void main(String[] args) {
        var schedule = new BoardChipTickScript.BoardChipTick();
        long visits = 0;
        for (int count = -2; count <= 128; count++) {
            for (int occupied = 0; occupied <= 255; occupied++) {
                final int slots = count;
                final int present = occupied;
                int[] next = {0};
                boolean[] applied = new boolean[Math.max(count, 0)];
                schedule.Run(count, (phase, slot) -> {
                    int order = next[0]++;
                    if (phase != order / slots || slot != order % slots) {
                        throw new AssertionError("phase order");
                    }
                    if ((present & (1 << (slot % 8))) == 0) return;
                    if (phase == 0) {
                        applied[slot] = true;
                    } else {
                        for (int i = 0; i < slots; i++) {
                            if ((present & (1 << (i % 8))) != 0 && !applied[i]) {
                                throw new AssertionError("settled before all inputs");
                            }
                        }
                    }
                });
                if (next[0] != 2 * Math.max(count, 0)) throw new AssertionError("visit count");
                visits += next[0];
            }
        }
        System.out.println("BoardChipTick parity: " + visits + " ordered visits");
    }
}
