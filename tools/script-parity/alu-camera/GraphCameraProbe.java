import dev.yog.script.collections.generic.List;
import vlsi.parity.GraphCameraScript.GraphCamera;
import vlsi.parity.GraphNodeScript.GraphNode;
import vlsi.parity.GraphNodeGeometryScript.GraphNodeGeometry;
import vlsi.parity.GraphLabelScript.GraphLabel;
import vlsi.parity.GraphWireCurveScript.GraphWireCurve;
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

    private static void gridAndFit() {
        int cases = 0;
        for (float zoom : new float[]{0.4f, 0.59999996f, 0.6f, 0.6000001f, 0.75f, 1, 1.2345f, 3}) {
            for (float pan : new float[]{-40, -19.875f, -0.0f, 0, 0.125f, 19.875f, 40, 1024.5f}) {
                for (float x : new float[]{-9.75f, 0, 0.25f, 45}) {
                    var origin = new Vector2(x, -x);
                    var end = new Vector2(x + 83.5f, -x + 69.25f);
                    var camera = new GraphCamera(zoom, new Vector2(pan, -pan));
                    var expected = new java.util.ArrayList<Vector2>();
                    float step = zoom * 10;
                    if (step >= 6) {
                        float ox = pan % step, oy = -pan % step;
                        for (float px = origin.X + (ox < 0 ? ox + step : ox); px < end.X; px += step) {
                            for (float py = origin.Y + (oy < 0 ? oy + step : oy); py < end.Y; py += step) {
                                expected.add(new Vector2(px, py));
                            }
                        }
                    }
                    int[] count = {0};
                    camera.VisitGrid(origin, end, point -> {
                        var old = expected.get(count[0]++);
                        same(point.X, old.X);
                        same(point.Y, old.Y);
                    });
                    if (count[0] != expected.size()) throw new AssertionError("grid count");
                    cases++;
                }
            }
        }
        if (cases != 256) throw new AssertionError("grid cases");
        for (float width : new float[]{0, 10, 100, 1000}) {
            for (float height : new float[]{0, 10, 100, 1000}) {
                for (float right : new float[]{0, 30, 500, 2000}) {
                    for (float bottom : new float[]{0, 30, 500, 2000}) {
                        float h = width / right, v = height / bottom;
                        float old = Float.isNaN(h) ? v : Float.isNaN(v) ? h : Math.min(h, v);
                        var actual = GraphCamera.Fitted(new Vector2(width, height), new Vector2(right, bottom));
                        same(actual.Zoom, Math.min(1, Math.max(0.4f, old)));
                        same(actual.Pan.X, 0);
                        same(actual.Pan.Y, 0);
                    }
                }
            }
        }
        System.out.println("ALU GRID JVM PASS: 256 grids, 256 fits");
    }

    private static void fitNodes() {
        int cases = 0;
        for (float width : new float[]{0, 10, 100, 1000, Float.NaN}) {
            for (float height : new float[]{0, 10, 100, 1000, Float.NaN}) {
                for (int count : new int[]{0, 1, 2, 9, 64, 256}) {
                    for (int seed = 0; seed < 8; seed++) {
                        var nodes = new List<GraphNode>();
                        float right = width, bottom = height;
                        for (int i = 0; i < count; i++) {
                            float x = (i + seed) % 13 == 0 ? Float.NaN : (i * 37 + seed * 17) % 1000 - 200;
                            float y = (i + seed) % 7 == 0 ? Float.NaN : (i * 23 + seed * 67) % 1300 - 100;
                            var g = new GraphNodeGeometry(new Vector2(x, y), new Vector2(27.5f, 43.25f), 5, 1);
                            nodes.add(new GraphNode(i, g, "", true, new List<GraphLabel>()));
                            if (!Float.isNaN(x) && (Float.isNaN(right) || x + 27.5f > right)) right = x + 27.5f;
                            if (!Float.isNaN(y) && (Float.isNaN(bottom) || y + 43.25f > bottom)) bottom = y + 43.25f;
                        }
                        float h = width / (right + 4), v = height / (bottom + 4);
                        float scale = Float.isNaN(h) ? v : Float.isNaN(v) ? h : Math.min(h, v);
                        var actual = GraphCamera.FitNodes(new Vector2(width, height), nodes);
                        same(actual.Zoom, Math.min(1, Math.max(0.4f, scale)));
                        same(actual.Pan.X, 0);
                        same(actual.Pan.Y, 0);
                        if (nodes.size() != count) throw new AssertionError("borrowed nodes changed");
                        cases++;
                    }
                }
            }
        }
        if (cases != 1200) throw new AssertionError("node fit cases");
        System.out.println("ALU NODE FIT JVM PASS: 1200 cases using production GraphNode");
    }

    private static void wireStroke() {
        int cases = 0;
        for (float x1 : new float[]{-1000, -0.0f, 0, 10, 100, 5000}) {
            for (float x2 : new float[]{-1000, -0.0f, 0, 10, 100, 5000}) {
                for (float y1 : new float[]{-50, 0, 100}) {
                    for (float y2 : new float[]{-50, 0, 100}) {
                        float pull = x2 >= x1
                            ? Math.min(60, Math.max(6, (x2-x1)/2))
                            : Math.min(80, Math.max(30, (x1-x2)/2));
                        int steps = (int)Math.min(2000, Math.max(8, pull*2+Math.abs(x2-x1)+Math.abs(y2-y1)));
                        var curve = new GraphWireCurve(new Vector2(x1,y1), new Vector2(x2,y2));
                        for (float width : new float[]{1.5f, 3.0f}) {
                            float half = width/2;
                            int[] count = {0};
                            curve.VisitStroke(width, (min, max) -> {
                                float t = (float)count[0]++/steps, u = 1-t;
                                float a=u*u*u,b=3*u*u*t,c=3*u*t*t,d=t*t*t;
                                float x=a*x1+b*(x1+pull)+c*(x2-pull)+d*x2;
                                float y=a*y1+b*y1+c*y2+d*y2;
                                same(min.X,x-half);
                                same(min.Y,y-half);
                                same(max.X,x+half);
                                same(max.Y,y+half);
                            });
                            if (count[0] != steps+1) throw new AssertionError("stroke count");
                            cases++;
                        }
                    }
                }
            }
        }
        if (cases != 648) throw new AssertionError("stroke cases");
        System.out.println("ALU STROKE JVM PASS: 648 strokes");
    }

    public static void main(String[] args) {
        new GraphCameraProbe().run();
        gridAndFit();
        fitNodes();
        wireStroke();
    }
}
