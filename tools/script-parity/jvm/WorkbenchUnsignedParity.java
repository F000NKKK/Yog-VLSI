package vlsi.parity;

import java.math.BigInteger;
import java.util.Random;

/** Exercises the authored workbench presentation without signed-value adapters. */
public final class WorkbenchUnsignedParity {
    private static BigInteger unsigned(long value) {
        return new BigInteger(Long.toUnsignedString(value));
    }

    private static String format(BigInteger amount, BigInteger basis) {
        var parts = amount.divideAndRemainder(basis);
        var whole = parts[0];
        var tenth = parts[1].multiply(BigInteger.TEN).divide(basis);
        if (whole.compareTo(BigInteger.TEN) < 0 && tenth.signum() != 0) {
            return whole + "." + tenth;
        }
        long[] scales = {1_000_000_000_000L, 1_000_000_000L, 1_000_000L, 1_000L};
        String[] suffixes = {"t", "b", "m", "k"};
        for (int i = 0; i < scales.length; ++i) {
            var scale = BigInteger.valueOf(scales[i]);
            if (whole.compareTo(scale) >= 0) {
                parts = whole.divideAndRemainder(scale);
                tenth = parts[1].multiply(BigInteger.TEN).divide(scale);
                return parts[0].toString() + (parts[0].compareTo(BigInteger.TEN) < 0
                        && tenth.signum() != 0 ? "." + tenth : "") + suffixes[i];
            }
        }
        return whole.toString();
    }

    public static void main(String[] args) {
        var model = new WorkbenchViewModelScript.WorkbenchViewModel();
        var random = new Random(0xBEEFL);
        long[] bounds = {0, 1, 2, 8, 9, 10, 89, 90, 999, 1000, 1099, 9999,
                1_000_000, 1_000_000_000, 1_000_000_000_000L,
                Long.MAX_VALUE, Long.MIN_VALUE, -2, -1};
        int checked = 0;
        for (long scale : new long[]{1, 4, 9, 64, Long.MIN_VALUE, -1}) {
            for (int i = 0; i < 256; ++i) {
                long stored = i < bounds.length ? bounds[i] : random.nextLong();
                long required = i < bounds.length ? bounds[bounds.length - i - 1] : random.nextLong();
                for (boolean hasDesign : new boolean[]{true, false}) {
                    for (boolean chipFree : new boolean[]{true, false}) {
                        var result = model.Project(new long[]{stored}, new long[]{required},
                                new long[]{scale}, hasDesign, chipFree, 16, 6);
                        var s = unsigned(stored);
                        var r = unsigned(required);
                        var basis = unsigned(scale);
                        boolean met = s.compareTo(r) >= 0;
                        var row = result.Materials().get(0);
                        float expected = 16f * Math.min(1f, (float)Math.log10(
                                s.divide(basis).floatValue() + 1f) / 6f);
                        if (!result.Valid() || result.CanFabricate() != (hasDesign && chipFree && met)
                                || row.CostMet() != met || !row.Stored().equals(format(s, basis))
                                || !row.Required().equals(format(r, basis))
                                || Math.abs(row.Vial() - expected) > 0.00001f) {
                            throw new AssertionError("unsigned presentation " + s + " / " + r + " / " + basis
                                    + ": actual=" + row + ", expected=" + format(s, basis) + "/"
                                    + format(r, basis) + ", vial=" + expected + ", met=" + met);
                        }
                        checked++;
                    }
                }
            }
        }
        if (model.Project(new long[]{1}, new long[]{1}, new long[]{0}, true, true, 16, 6).Valid()
                || model.Project(new long[]{1}, new long[]{}, new long[]{1}, true, true, 16, 6).Valid()) {
            throw new AssertionError("invalid resource state accepted");
        }
        System.out.println("PASS: " + checked + " actual JVM unsigned workbench projections");
    }
}
