package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.CellElectricalScript.CellElectrical;
import vlsi.parity.CellElectricalScript.PowerReception;
import vlsi.parity.CellElectricalScript.PowerBeforeWire;
import vlsi.parity.WirePropagationScript.WirePropagation;
import vlsi.parity.WirePropagationScript.WireWorkspace;
import vlsi.parity.WireTopologyScript.WireTopology;

/** Compare the actual native cell semantics and composed JVM electrical passes. */
public final class ElectricalParity {
    private static ByteBuffer read(String path, int magic) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(path))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != magic || data.getInt() != 1) throw new IllegalArgumentException("unexpected fixture");
        return data;
    }

    private static int[] array(ByteBuffer data, int length) {
        int[] values = new int[length];
        for (int i = 0; i < length; i++) values[i] = data.getInt();
        return values;
    }

    private static void equal(int[] expected, int[] actual, String label) {
        if (!Arrays.equals(expected, actual)) throw new AssertionError(label + ": differing entry " + Arrays.mismatch(expected, actual));
    }

    private static void equalElectrical(int[] expected, CellElectrical electrical, String label) {
        if (expected.length != electrical.Count() * 4) throw new AssertionError(label + ": count");
        for (int i = 0; i < electrical.Count(); i++) {
            int mask = 0, weak = 0, strong = 0;
            for (int face = 0; face < 6; face++) {
                if (electrical.Connects(i, face)) mask |= 1 << face;
                weak |= electrical.WeakAt(i, face) << (face * 4);
                strong |= electrical.StrongAt(i, face) << (face * 4);
            }
            if (electrical.Kind(i) != expected[i * 4] || mask != expected[i * 4 + 1]
                || weak != expected[i * 4 + 2] || strong != expected[i * 4 + 3])
                throw new AssertionError(label + ": rank " + i);
        }
    }

    private static int cells(String file) throws Exception {
        ByteBuffer data = read(file, 0x454c4556);
        int cases = 0;
        var electrical = new CellElectrical(1);
        while (data.hasRemaining()) {
            int[] codes = {data.getInt()}, powers = {data.getInt()}, ports = {data.getInt()}, watched = {data.getInt()};
            int[] expected = array(data, 4);
            if (!electrical.Calculate(codes, powers, ports, watched)) throw new AssertionError("cell state");
            equalElectrical(expected, electrical, "cell " + cases + " code " + codes[0]);
            cases++;
        }
        return cases;
    }

    private static void phases(String file) throws Exception {
        ByteBuffer data = read(file, 0x53485056);
        var workspace = new WireWorkspace();
        PowerReception reception = null;
        PowerBeforeWire before = null;
        CellElectrical electrical = null;
        int[] previous = null, previousCells = null, near = null, slopes = null;
        int previousSize = -1;
        int cases = 0;
        long cells = 0, wireCount = 0, graphChanges = 0, geometryChanges = 0, neighborRanks = 0;
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt();
            int[] indices = array(data, count);
            int[] codes = new int[count], powers = new int[count], ports = new int[count], watched = new int[count];
            for (int i = 0; i < count; i++) {
                codes[i] = data.getInt(); powers[i] = data.getInt(); ports[i] = data.getInt(); watched[i] = data.getInt();
            }
            int[] expectedElectrical = array(data, count * 4);
            int[] expectedNear = array(data, count * 6), expectedSlopes = array(data, count * 8);
            int[] expectedBefore = array(data, count * 3);
            int[] expectedPower = array(data, count);
            int[] expectedAfter = array(data, count * 2);
            if (size != previousSize || !Arrays.equals(previousCells, indices)) {
                int[] geometry = WireTopology.BuildNeighborhood(size, indices);
                if (geometry.length != count * 14) throw new AssertionError("rejected geometry");
                near = Arrays.copyOfRange(geometry, 0, count * 6);
                slopes = Arrays.copyOfRange(geometry, count * 6, geometry.length);
                previousSize = size;
                previousCells = indices;
                reception = new PowerReception(count);
                before = new PowerBeforeWire(count);
                electrical = new CellElectrical(count);
                geometryChanges++;
            }
            if (electrical == null || !electrical.Calculate(codes, powers, ports, watched))
                throw new AssertionError("rejected electrical phase");
            equalElectrical(expectedElectrical, electrical, "electrical cells " + cases);
            equal(expectedNear, near, "native direct neighbor ranks " + cases);
            equal(expectedSlopes, slopes, "native slope ranks " + cases);
            neighborRanks += (long) count * 14;
            if (before == null || !before.Calculate(electrical, near, slopes))
                throw new AssertionError("rejected pre-wire phase " + cases);
            for (int i = 0; i < count; i++) {
                if (before.WirePoints(i) != expectedBefore[i * 3]
                    || before.SolidStrong(i) != expectedBefore[i * 3 + 1]
                    || before.WireSource(i) != expectedBefore[i * 3 + 2])
                    throw new AssertionError("pre-wire phases " + cases + ": rank " + i);
            }
            int[] relevant = new int[count], kinds = new int[count];
            int included = 0;
            for (int i = 0; i < count; i++) {
                int kind = electrical.Kind(i);
                if (kind != 0) { relevant[included] = indices[i]; kinds[included++] = kind; }
            }
            int[] graph = WireTopology.BuildTopology(size, Arrays.copyOf(relevant, included), Arrays.copyOf(kinds, included));
            int wires = graph[0];
            int[] offsets = Arrays.copyOfRange(graph, wires + 2, wires * 2 + 3);
            int[] links = Arrays.copyOfRange(graph, wires * 2 + 3, graph.length);
            if (!Arrays.equals(previous, graph)) {
                if (!workspace.ReplaceTopology(offsets, links)) throw new AssertionError("rejected graph");
                previous = graph;
                graphChanges++;
            }
            int[] sources = new int[wires];
            int seen = 0;
            for (int i = 0; i < count; i++) {
                if (electrical.Kind(i) == 1) {
                    if (indices[i] != graph[seen + 2]) throw new AssertionError("wire source order");
                    sources[seen++] = before.WireSource(i);
                }
            }
            if (seen != wires || !workspace.Settle(sources)) throw new AssertionError("rejected sources");
            int[] actualPower = new int[count];
            seen = 0;
            for (int i = 0; i < count; i++) if (electrical.Kind(i) == 1) actualPower[i] = workspace.Level(seen++);
            equal(expectedPower, actualPower, "wire levels " + cases);
            if (reception == null || !reception.Calculate(electrical, near, before, actualPower))
                throw new AssertionError("rejected post-wire phase " + cases);
            for (int i = 0; i < count; i++) {
                if (reception.SolidWeak(i) != expectedAfter[i * 2]
                    || reception.Received(i) != expectedAfter[i * 2 + 1])
                    throw new AssertionError("post-wire phases " + cases + ": rank " + i);
            }
            cases++;
            cells += count;
            wireCount += wires;
        }
        System.out.printf("%d native electrical snapshots, %d active cells, %d wire levels, %d topology changes: exact composed JVM match%n", cases, cells, wireCount, graphChanges);
        System.out.printf("%d direct/slope ranks exact; %d JVM geometry rebuilds, reusing unchanged cell layouts%n", neighborRanks, geometryChanges);
    }

    /** All resident phases retain independent columns and reject malformed input atomically. */
    private static void receptionOwnership() {
        int[] codes = {9 + 256 + 2 * 512, 1};
        int[] near = {-1, -1, 1, -1, -1, -1, -1, -1, -1, 0, -1, -1};
        int[] slopes = new int[16], zero = new int[2];
        Arrays.fill(slopes, -1);
        int[] input = {7, 0};
        var electricalA = new CellElectrical(2);
        var electricalB = new CellElectrical(2);
        var preA = new PowerBeforeWire(2);
        var preB = new PowerBeforeWire(2);
        var a = new PowerReception(2);
        var b = new PowerReception(2);
        if (!electricalA.Calculate(codes, input, zero, zero) || electricalA.StrongAt(0, 2) != 7
            || !preA.Calculate(electricalA, near, slopes) || preA.SolidStrong(1) != 7
            || !a.Calculate(electricalA, near, preA, zero) || a.SolidWeak(1) != 7 || a.Received(0) != 7)
            throw new AssertionError("initial power phases");
        input[0] = 3;
        if (!electricalB.Calculate(codes, input, zero, zero) || electricalB.StrongAt(0, 2) != 3 || electricalA.StrongAt(0, 2) != 7
            || !preB.Calculate(electricalB, near, slopes) || preB.SolidStrong(1) != 3 || preA.SolidStrong(1) != 7
            || !b.Calculate(electricalB, near, preB, zero) || b.SolidWeak(1) != 3 || b.Received(0) != 3
            || a.SolidWeak(1) != 7 || a.Received(0) != 7)
            throw new AssertionError("power phase columns aliased");
        // The last invalid cell must not update the earlier changed source.
        if (electricalA.Calculate(codes, new int[] {1, 16}, zero, zero) || electricalA.StrongAt(0, 2) != 7
            || electricalA.Calculate(codes, new int[0], zero, zero)
            || preA.Calculate(electricalA, near, new int[0]) || preA.SolidStrong(1) != 7
            || a.Calculate(electricalA, near, new PowerBeforeWire(0), zero) || a.SolidWeak(1) != 7 || a.Received(0) != 7)
            throw new AssertionError("invalid input changed power phases");
        codes[1] = 0;
        if (!electricalA.Calculate(codes, input, zero, zero) || electricalA.IsSolid(1)
            || !preA.Calculate(electricalA, near, slopes) || preA.SolidStrong(1) != 0
            || !a.Calculate(electricalA, near, preA, zero) || a.SolidWeak(1) != 0 || a.Received(0) != 0
            || b.SolidWeak(1) != 3 || b.Received(0) != 3)
            throw new AssertionError("stale non-solid power or cross-board mutation");

        codes[1] = 3; input[0] = 5;
        if (!electricalA.Calculate(codes, input, zero, zero) || !electricalA.IsWire(1)
            || !preA.Calculate(electricalA, near, slopes) || preA.WirePoints(1) == 0 || preA.WireSource(1) != 5)
            throw new AssertionError("wire shape and external seed");
        codes[0] = 0; codes[1] = 0;
        if (!electricalA.Calculate(codes, input, zero, zero) || electricalA.Connects(0, 2)
            || electricalA.WeakAt(0, 2) != 0 || electricalA.StrongAt(0, 2) != 0
            || !preA.Calculate(electricalA, near, slopes) || preA.WirePoints(1) != 0 || preA.WireSource(1) != 0)
            throw new AssertionError("stale electrical or wire columns");
    }

    public static void main(String[] args) throws Exception {
        receptionOwnership();
        System.out.printf("%d native cell-state cases: exact kind, connection and directional emissions%n", cells(args[0]));
        phases(args[1]);
    }
}
