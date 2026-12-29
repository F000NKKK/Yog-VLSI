package vlsi.parity;

/** Compare actual authored Display color conversion with the original byte formula. */
public final class GraphicsColorParity {
    private static int pixel(float value) {
        return Math.max(0, Math.min(255, (int) value));
    }

    private static int original(int component, int max, float light) {
        return pixel(component * 255.0f / max * light);
    }

    private static void compare(DecodedRgb332Script.DecodedRgb332 decoded, int color, float light) {
        var shaded = decoded.Shade(light);
        if (pixel(shaded.Red()) != original(color >> 5, 7, light)
                || pixel(shaded.Green()) != original((color >> 2) & 7, 7, light)
                || pixel(shaded.Blue()) != original(color & 3, 3, light)
                || pixel(shaded.Alpha()) != 255) {
            throw new AssertionError("RGB332 " + color + ", light " + light);
        }
    }

    public static void main(String[] args) {
        int random = 0x9E3779B9;
        long comparisons = 0;
        float[] special = {0.0f, -0.0f, 1.0f, -1.0f, Float.POSITIVE_INFINITY,
                Float.NEGATIVE_INFINITY, Float.NaN, Float.MAX_VALUE, -Float.MAX_VALUE};
        for (int color = 0; color <= 255; color++) {
            var decoded = DisplayColorCodecScript.DisplayColorCodec.Decode(color);
            for (float light : special) {
                compare(decoded, color, light);
                comparisons++;
            }
            for (int i = 0; i < 4096; i++) {
                compare(decoded, color, (i - 1024.0f) / 1024.0f);
                comparisons++;
            }
            for (int i = 0; i < 4096; i++) {
                random ^= random << 13;
                random ^= random >>> 17;
                random ^= random << 5;
                compare(decoded, color, Float.intBitsToFloat(random));
                comparisons++;
            }
        }
        System.out.println("PASS: " + comparisons + " actual JVM RGB332 shade comparisons");
    }
}
