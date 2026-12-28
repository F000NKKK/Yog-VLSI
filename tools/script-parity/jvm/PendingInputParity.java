package vlsi.parity;

import java.util.ArrayList;
import java.util.List;

/** Actual authored PendingInputs compiled to Java; no Minecraft or JNI. */
public final class PendingInputParity {
    private static void check(boolean condition, String detail) {
        if (!condition) {
            throw new AssertionError(detail);
        }
    }

    private static void boundaryWords() {
        var pending = new PendingInputsScript.PendingInputs();
        pending.Register(0xffffffffL, 1);
        pending.Register(3L, 255);
        pending.Register(0x80000000L, 4);
        pending.Register(17L, 0);
        pending.Set(0xffffffffL, 16);
        pending.Set(17L, 255);
        pending.Set(3L, 0);
        pending.Set(0x80000000L, 128);
        pending.Set(17L, 0);
        pending.Set(3L, 255);
        var transientWords = new ArrayList<Integer>();
        var finalWords = new ArrayList<Integer>();
        pending.Take((id, value) -> { transientWords.add(id); transientWords.add(value); },
                (id, value) -> { finalWords.add(id); finalWords.add(value); });
        check(transientWords.equals(List.of(3, 0, 17, 255)), "transient frame");
        check(finalWords.equals(List.of(3, 255, 17, 0, Integer.MIN_VALUE, 128, -1, 16)),
                "unsigned ordering and signed wire words");
    }

    private static void threeChanges(int original, int x, int y, int z) {
        var pending = new PendingInputsScript.PendingInputs();
        pending.Register(0xffffffffL, original);
        int first = -1;
        for (int level : new int[]{x, y, z}) {
            if (first < 0 && level != original) {
                first = level;
            }
            pending.Set(0xffffffffL, level);
        }
        var transientWords = new ArrayList<Integer>();
        var finalWords = new ArrayList<Integer>();
        pending.Take((id, value) -> { transientWords.add(id); transientWords.add(value); },
                (id, value) -> { finalWords.add(id); finalWords.add(value); });
        if (first < 0) {
            check(transientWords.isEmpty() && finalWords.isEmpty(), "unchanged");
        } else {
            check(finalWords.equals(List.of(-1, z)), "final");
            check(z == original ? transientWords.equals(List.of(-1, first)) : transientWords.isEmpty(),
                    "transient");
        }
    }

    public static void main(String[] args) {
        boundaryWords();
        for (int original = 0; original < 16; original++) {
            for (int x = 0; x < 16; x++) {
                for (int y = 0; y < 16; y++) {
                    for (int z = 0; z < 16; z++) {
                        threeChanges(original, x, y, z);
                    }
                }
            }
        }
        System.out.println("PASS: 65536 coalesced sequences and unsigned boundary words");
    }
}
