package vlsi.parity;

/** Run the production lighting service against the pre-vector scalar implementation. */
public final class GraphicsLightingParity {
    private static float original(float[][] points) {
        float[] a = points[0], b = points[1], c = points[2];
        float ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2];
        float vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
        float nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
        float lx = -0.4f, ly = 0.6f, lz = 0.7f;
        float lightLength = (float) Math.sqrt(lx * lx + ly * ly + lz * lz);
        lx /= lightLength;
        ly /= lightLength;
        lz /= lightLength;
        float magnitude = (float) Math.sqrt(nx * nx + ny * ny + nz * nz);
        float length = magnitude > 0.000001f ? magnitude : 0.000001f;
        float lit = (nx * lx + ny * ly + nz * lz) / length;
        float diffuse = lit > 0f ? lit : 0f;
        return 0.3f + (1f - 0.3f) * diffuse;
    }

    private static ViewVertexScript.ViewVertex vertex(float[] p) {
        return new ViewVertexScript.ViewVertex(p[0],p[1],p[2]);
    }

    private static void compare(FaceLightingScript.FaceLighting lighting, float[][] p) {
        float expected = original(p);
        float actual = lighting.Shade(vertex(p[0]),vertex(p[1]),vertex(p[2]));
        if (Float.floatToRawIntBits(actual) != Float.floatToRawIntBits(expected)) {
            throw new AssertionError(java.util.Arrays.deepToString(p) + ": " + actual + " != " + expected);
        }
    }

    public static void main(String[] args) {
        var lighting = new FaceLightingScript.FaceLighting();
        int random = 0x9E3779B9;
        long comparisons = 0;
        for (int trial=0; trial<32768; trial++) {
            float[][] p = new float[3][3];
            for (float[] row : p) {
                for (int j=0; j<3; j++) {
                    random ^= random << 13;
                    random ^= random >>> 17;
                    random ^= random << 5;
                    row[j] = trial % 2 == 0 ? (random & 4095) * 0.25f - 512f : Float.intBitsToFloat(random);
                }
            }
            compare(lighting,p);
            comparisons++;
        }
        float[] special = {0f,-0f,Float.MIN_VALUE,-Float.MIN_VALUE,1e-7f,-1e-7f,1e-6f,-1e-6f,
            Float.MAX_VALUE,-Float.MAX_VALUE,Float.POSITIVE_INFINITY,Float.NEGATIVE_INFINITY,Float.NaN};
        for (int coordinate=0; coordinate<9; coordinate++) {
            for (float value : special) {
                for (boolean opposite : new boolean[]{false,true}) {
                    float[][] p = {{0f,0f,0f},{1f,0f,0f},{0f,1f,0f}};
                    p[coordinate/3][coordinate%3]=value;
                    if (opposite) {
                        float[] temp=p[1];
                        p[1]=p[2];
                        p[2]=temp;
                    }
                    compare(lighting,p);
                    comparisons++;
                }
            }
        }
        System.out.println("PASS: " + comparisons + " actual JVM face lighting comparisons");
    }
}
