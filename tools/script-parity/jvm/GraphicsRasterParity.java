package vlsi.parity;

import dev.yog.script.Ref;
import java.util.Arrays;

/** Compare production raster kernels with their pre-migration scalar writes. */
public final class GraphicsRasterParity {
    private static void paint(int[] pixels, int index, int[] color) {
        for (int channel = 0; channel < 4; channel++) pixels[index + channel] = color[channel];
    }

    private static void line(int[] pixels, int w, int h, int x, int y, int x1, int y1, int[] color) {
        int dx = Math.abs(x1 - x), dy = -Math.abs(y1 - y);
        int sx = x < x1 ? 1 : -1, sy = y < y1 ? 1 : -1;
        int error = dx + dy;
        int limit = Math.min(2 * (w + h) + dx - dy, 131072);
        for (int step = 0; step < limit; step++) {
            if (x >= 0 && x < w && y >= 0 && y < h) paint(pixels, (y * w + x) * 4, color);
            if (x == x1 && y == y1) break;
            int doubled = 2 * error;
            if (doubled >= dy) { error += dy; x += sx; }
            if (doubled <= dx) { error += dx; y += sy; }
        }
    }

    private static float edge(float[] a, float[] b, float x, float y) {
        return (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    }

    private static int low(float[][] p, int axis) {
        float m = Float.MAX_VALUE;
        for (float[] v : p) if (v[axis] < m) m = v[axis];
        return (int) Math.max(0, Math.floor(m));
    }

    private static int high(float[][] p, int axis, int size) {
        float m = -Float.MAX_VALUE;
        for (float[] v : p) if (v[axis] > m) m = v[axis];
        return (int) Math.min(Math.ceil(m), (float) size - 1);
    }

    private static void triangle(int[] pixels, float[] depth, int w, int h, float[][] p, int[] color) {
        float area = edge(p[0], p[1], p[2][0], p[2][1]);
        if (Math.abs(area) < 0.000001f) return;
        for (int y = low(p, 1); y <= high(p, 1, h); y++) {
            for (int x = low(p, 0); x <= high(p, 0, w); x++) {
                float fx = x + 0.5f, fy = y + 0.5f;
                float a = edge(p[1], p[2], fx, fy) / area;
                float b = edge(p[2], p[0], fx, fy) / area;
                float c = edge(p[0], p[1], fx, fy) / area;
                if (a >= 0 && b >= 0 && c >= 0) {
                    float z = a * p[0][2] + b * p[1][2] + c * p[2][2];
                    int i = y * w + x;
                    if (z >= depth[i]) { depth[i] = z; paint(pixels, i * 4, color); }
                }
            }
        }
    }

    public static void main(String[] args) {
        int lineCases = 0, triangleCases = 0;
        int[] actual = new int[9 * 7 * 4], expected = new int[actual.length];
        Ref<int[]> buffer = new Ref<>(actual);
        int[] ink = {0x12, 0x34, 0x56, 0xff};
        for (int x = -3; x <= 11; x++) for (int y = -3; y <= 9; y++) {
            for (int x1 = -3; x1 <= 11; x1++) for (int y1 = -3; y1 <= 9; y1++) {
                Arrays.fill(actual, 0); Arrays.fill(expected, 0);
                new RasterSegmentScript.RasterSegment(x,y,x1,y1).Draw(buffer,9,7,ink);
                line(expected,9,7,x,y,x1,y1,ink);
                if (buffer.value != actual || !Arrays.equals(actual, expected)) throw new AssertionError("line");
                lineCases++;
            }
        }
        int w = 13, h = 9;
        actual = new int[w * h * 4]; expected = new int[actual.length];
        buffer.value = actual;
        float[] depth = new float[w * h], expectedDepth = new float[depth.length];
        Ref<float[]> depths = new Ref<>(depth);
        java.util.Random random = new java.util.Random(0xDEADBEEFL);
        for (int trial = 0; trial < 16384; trial++) {
            float[][] p = new float[3][3];
            for (float[] v : p) for (int axis = 0; axis < 3; axis++) v[axis] = random.nextInt(128) * 0.25f - 8;
            if (trial % 16 == 0) {
                Arrays.fill(actual, 0); Arrays.fill(expected, 0);
                Arrays.fill(depth, -Float.MAX_VALUE); Arrays.fill(expectedDepth, -Float.MAX_VALUE);
            }
            ink[0] = trial & 255;
            new RasterTriangleScript.RasterTriangle(p[0][0],p[0][1],p[0][2],p[1][0],p[1][1],p[1][2],p[2][0],p[2][1],p[2][2]).Draw(buffer,depths,w,h,ink);
            triangle(expected,expectedDepth,w,h,p,ink);
            if (buffer.value != actual || depths.value != depth || !Arrays.equals(actual,expected)) throw new AssertionError("triangle pixels");
            for (int i = 0; i < depth.length; i++) if (Float.floatToRawIntBits(depth[i]) != Float.floatToRawIntBits(expectedDepth[i])) throw new AssertionError("triangle depth");
            triangleCases++;
        }
        System.out.printf("PASS: %d line and %d triangle JVM raster comparisons%n", lineCases, triangleCases);
    }
}
