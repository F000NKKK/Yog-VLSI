import java.util.ArrayList;
import java.math.BigInteger;
import vlsi.parity.GraphChipIndexScript.GraphChipIndex;
import dev.yog.script.numerics.Vector2;
import vlsi.parity.GraphColumnLayoutScript.GraphColumnLayout;
import vlsi.parity.GraphPositionIndexScript.GraphPositionIndex;

/** The native layout and position oracles on the real compiled JVM target. */
public final class GraphLayoutProbe {
    private static void same(float actual, float expected) {
        if (Float.isNaN(expected) ? !Float.isNaN(actual)
                : Float.floatToRawIntBits(actual) != Float.floatToRawIntBits(expected)) {
            throw new AssertionError(actual + " != " + expected);
        }
    }

    private static void same(Float actual, Float expected) {
        if (actual == null || expected == null) {
            if (actual != expected) throw new AssertionError("presence");
        } else {
            same(actual.floatValue(), expected.floatValue());
        }
    }

    private static void sweeps() {
        for (int maximum = 0; maximum <= 255; maximum++) {
            var actual = new ArrayList<Integer>();
            GraphColumnLayout.VisitSweeps(maximum, (depth, backward, combine) ->
                actual.add(depth | (backward ? 256 : 0) | (combine ? 512 : 0)));
            var expected = new ArrayList<Integer>();
            for (int d = 0; d <= maximum; d++) expected.add(d);
            for (int d = maximum - 1; d >= 0; d--) expected.add(d | 256);
            for (int d = 0; d <= maximum; d++) expected.add(d | 512);
            if (!actual.equals(expected)) throw new AssertionError("sweeps " + maximum);
        }
        Float[] sources = {null, -0.0f, 0.0f, 1.0f, -3.0f,
            Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, Float.intBitsToFloat(0x7fc01234)};
        for (Float a : sources) for (Float b : sources) for (boolean combine : new boolean[]{false,true}) {
            Float expected = a != null && b != null && combine ? Float.valueOf((a + b) / 2.0f)
                : a != null ? a : b;
            same(GraphColumnLayout.ResolveFeed(a, b, combine), expected);
        }
    }

    private static void stack() {
        int random = 0x8c4af983;
        for (int batch = 0; batch < 256; batch++) {
            float floor = 2.0f, actualFloor = floor;
            for (int rank = 0; rank < 1024; rank++) {
                random = random * 1664525 + 1013904223;
                Float feed = switch ((batch + rank) % 13) {
                    case 0 -> null;
                    case 1 -> 0.0f;
                    case 2 -> -0.0f;
                    case 3 -> Float.NaN;
                    case 4 -> Float.NEGATIVE_INFINITY;
                    case 5 -> rank > 900 ? Float.POSITIVE_INFINITY : Float.intBitsToFloat(random);
                    default -> Float.intBitsToFloat(random);
                };
                float h = 12.0f + (Integer.remainderUnsigned(random,512) + 1) * 10.0f + 2.0f;
                float preferred = feed == null ? floor : feed - 12.0f - 10.0f / 2.0f;
                float expected = preferred > floor ? preferred : floor;
                float actual = GraphColumnLayout.Place(actualFloor, feed);
                same(actual, expected);
                floor = expected + h + 10.0f;
                actualFloor = GraphColumnLayout.Advance(actual, h);
                same(actualFloor, floor);
            }
        }
    }

    private static void positions() {
        var index = new GraphPositionIndex();
        for (int slot = 0; slot < 256; slot++) if (index.Position(slot) != null)
            throw new AssertionError("empty");
        var first = new Vector2(-0.0f, 1.0f);
        index.Set(255, first);
        first.X = 9.0f;
        same(index.Position(255).X, -0.0f);
        index.Set(255, new Vector2(0.0f, 2.0f));
        index.Set(0, new Vector2(1.0f, -0.0f));
        same(index.Position(255).Y, 2.0f);
        same(index.Position(0).Y, -0.0f);
        if (index.Position(1) != null) throw new AssertionError("unset");
        for (int slot = 0; slot < 256; slot++)
            index.Set(slot, new Vector2(Float.intBitsToFloat(0x7fc00000 + slot), slot));
        for (int slot = 0; slot < 256; slot++) {
            Vector2 value = index.Position(slot);
            if (Float.floatToRawIntBits(value.X) != 0x7fc00000 + slot)
                throw new AssertionError("NaN payload " + slot);
            same(value.Y, (float)slot);
            value.Y = -1.0f;
            same(index.Position(slot).Y, (float)slot);
        }
    }

    private static void sharedIndex() {
        int cases = 0;
        for (int count : new int[]{0, 1, 2, 4, 16, 64, 256, 514, 1024, Integer.MAX_VALUE}) {
            for (int slots : new int[]{256, 514}) for (int divisor : new int[]{1, 2}) {
                long threshold = count == 0 ? 0 : (((long)slots + count) * divisor + divisor - 1) / count;
                long[] samples = {Math.max(threshold - 1, 0), threshold, threshold + 1, 0xffffffffL, -1L};
                BigInteger cost = BigInteger.valueOf((long)slots + count);
                for (int i = 0; i < 4096 + samples.length; i++) {
                    long requests = i < 4096 ? i : samples[i - 4096];
                    BigInteger product = new BigInteger(Long.toUnsignedString(requests))
                        .multiply(BigInteger.valueOf(count)).divide(BigInteger.valueOf(divisor));
                    boolean expected = product.compareTo(cost) > 0;
                    if (GraphChipIndex.WorthIndexing(count, requests, slots, divisor) != expected)
                        throw new AssertionError("policy count=" + count + " requests=" + Long.toUnsignedString(requests));
                    cases++;
                }
            }
        }
        int[] keys = {0, 256, 1, 513, 256, 0, 42};
        var index = new GraphChipIndex(514);
        var reads = new ArrayList<Integer>();
        index.Build(keys.length, i -> { reads.add(i); return keys[i]; });
        if (reads.size() != keys.length) throw new AssertionError("build count");
        for (int i = 0; i < keys.length; i++) if (reads.get(i) != i) throw new AssertionError("build order");
        for (int key = 0; key < 514; key++) {
            int wanted = -1;
            for (int i = 0; i < keys.length; i++) if (keys[i] == key) { wanted = i; break; }
            reads.clear();
            int found = GraphChipIndex.Find(keys.length, key, i -> { reads.add(i); return keys[i]; });
            if (found != wanted || index.get_Item(key) != wanted) throw new AssertionError("first match " + key);
            int length = wanted < 0 ? keys.length : wanted + 1;
            if (reads.size() != length) throw new AssertionError("scan count");
            for (int i = 0; i < length; i++) if (reads.get(i) != i) throw new AssertionError("scan order");
        }
        if (cases != 164040) throw new AssertionError("policy cases " + cases);
        System.out.println("ALU SHARED INDEX JVM PASS: " + cases + " thresholds, 514 slots");
    }

    public static void main(String[] args) {
        sweeps();
        stack();
        positions();
        sharedIndex();
        System.out.println("ALU LAYOUT JVM PASS: 256 depths, 128 feeds, 262144 placements, 256 position slots");
    }
}
