import vlsi.parity.GraphCameraScript.GraphCamera;
import dev.yog.script.numerics.Vector2;

/** Real compiled JVM counterpart to the Rust camera parity test. */
public final class GraphCameraProbe {
    private int random = 0x243f6a88;

    private float next() {
        random ^= random << 13;
        random ^= random >>> 17;
        random ^= random << 5;
        return Float.intBitsToFloat(random);
    }

    private static void same(float actual, float expected) {
        if (Float.isNaN(expected) ? !Float.isNaN(actual)
                : Float.floatToRawIntBits(actual) != Float.floatToRawIntBits(expected)) {
            throw new AssertionError(actual + " != " + expected);
        }
    }

    private void run() {
        for (int i = 0; i < 65536; i++) {
            float zoom = next(), panX = next(), panY = next();
            float x = next(), y = next(), fromX = next(), fromY = next(), factor = next();
            var camera = new GraphCamera(zoom, new Vector2(panX, panY));
            var at = new Vector2(x, y);
            var from = new Vector2(fromX, fromY);
            var local = camera.ToLocal(at);
            same(local.X, panX + x * zoom);
            same(local.Y, panY + y * zoom);
            var world = camera.ToWorld(at);
            float worldX = (x - panX) / zoom, worldY = (y - panY) / zoom;
            same(world.X, worldX);
            same(world.Y, worldY);
            var panned = camera.Panned(from, at);
            same(panned.Zoom, zoom);
            same(panned.Pan.X, panX + x - fromX);
            same(panned.Pan.Y, panY + y - fromY);
            float bounded = Math.min(3.0f, Math.max(0.4f, zoom * factor));
            var zoomed = camera.Zoomed(factor, at);
            same(zoomed.Zoom, bounded);
            same(zoomed.Pan.X, x - worldX * bounded);
            same(zoomed.Pan.Y, y - worldY * bounded);
        }
        System.out.println("ALU CAMERA JVM PASS: 65536 binary32 cases");
    }

    public static void main(String[] args) {
        new GraphCameraProbe().run();
    }
}
