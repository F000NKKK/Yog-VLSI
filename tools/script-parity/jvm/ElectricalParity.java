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
import vlsi.parity.CellElectricalScript.WireTopologyFixture;
import vlsi.parity.CellElectricalScript.BoardGeometry;
import vlsi.parity.CellElectricalScript.WireShape;
import vlsi.parity.CellElectricalScript.WireSignal;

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
        var geometry = new BoardGeometry();
        int[] previous = null, previousCells = null;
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
                if (!geometry.Replace(size, indices) || geometry.Count() != count) throw new AssertionError("rejected geometry");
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
            for (int i = 0; i < count; i++) {
                if (geometry.Index(i) != indices[i] || geometry.Rank(indices[i]) != i)
                    throw new AssertionError("native sorted cell rank " + cases);
                for (int d = 0; d < 6; d++) {
                    if (geometry.Neighbor(i, d) != expectedNear[i * 6 + d])
                        throw new AssertionError("native direct neighbor ranks " + cases + ": " + i);
                }
                for (int d = 0; d < 4; d++) {
                    if (geometry.Above(i, d) != expectedSlopes[i * 8 + d]
                        || geometry.Below(i, d) != expectedSlopes[i * 8 + 4 + d])
                        throw new AssertionError("native slope ranks " + cases + ": " + i);
                }
            }
            neighborRanks += (long) count * 14;
            if (before == null || !before.Calculate(electrical, geometry))
                throw new AssertionError("rejected pre-wire phase " + cases);
            for (int i = 0; i < count; i++) {
                if (before.WirePoints(i) != expectedBefore[i * 3]
                    || before.SolidStrong(i) != expectedBefore[i * 3 + 1]
                    || before.WireSource(i) != expectedBefore[i * 3 + 2])
                    throw new AssertionError("pre-wire phases " + cases + ": rank " + i);
            }
            int[] graph = WireTopologyFixture.BuildTopology(geometry, electrical);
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
            if (reception == null || !reception.Calculate(electrical, geometry, before, actualPower))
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
        int[] zero = new int[2];
        var geometry = new BoardGeometry();
        if (!geometry.Replace(4, new int[] {0, 1})) throw new AssertionError("fixture geometry");
        int[] input = {7, 0};
        var electricalA = new CellElectrical(2);
        var electricalB = new CellElectrical(2);
        var preA = new PowerBeforeWire(2);
        var preB = new PowerBeforeWire(2);
        var a = new PowerReception(2);
        var b = new PowerReception(2);
        if (!electricalA.Calculate(codes, input, zero, zero) || electricalA.StrongAt(0, 2) != 7
            || !preA.Calculate(electricalA, geometry) || preA.SolidStrong(1) != 7
            || !a.Calculate(electricalA, geometry, preA, zero) || a.SolidWeak(1) != 7 || a.Received(0) != 7)
            throw new AssertionError("initial power phases");
        input[0] = 3;
        if (!electricalB.Calculate(codes, input, zero, zero) || electricalB.StrongAt(0, 2) != 3 || electricalA.StrongAt(0, 2) != 7
            || !preB.Calculate(electricalB, geometry) || preB.SolidStrong(1) != 3 || preA.SolidStrong(1) != 7
            || !b.Calculate(electricalB, geometry, preB, zero) || b.SolidWeak(1) != 3 || b.Received(0) != 3
            || a.SolidWeak(1) != 7 || a.Received(0) != 7)
            throw new AssertionError("power phase columns aliased");
        // The last invalid cell must not update the earlier changed source.
        if (electricalA.Calculate(codes, new int[] {1, 16}, zero, zero) || electricalA.StrongAt(0, 2) != 7
            || electricalA.Calculate(codes, new int[0], zero, zero)
            || preA.Calculate(electricalA, new BoardGeometry()) || preA.SolidStrong(1) != 7
            || a.Calculate(electricalA, geometry, new PowerBeforeWire(0), zero) || a.SolidWeak(1) != 7 || a.Received(0) != 7)
            throw new AssertionError("invalid input changed power phases");
        codes[1] = 0;
        if (!electricalA.Calculate(codes, input, zero, zero) || electricalA.IsSolid(1)
            || !preA.Calculate(electricalA, geometry) || preA.SolidStrong(1) != 0
            || !a.Calculate(electricalA, geometry, preA, zero) || a.SolidWeak(1) != 0 || a.Received(0) != 0
            || b.SolidWeak(1) != 3 || b.Received(0) != 3)
            throw new AssertionError("stale non-solid power or cross-board mutation");

        codes[1] = 3; input[0] = 5;
        if (!electricalA.Calculate(codes, input, zero, zero) || !electricalA.IsWire(1)
            || !preA.Calculate(electricalA, geometry) || preA.WirePoints(1) == 0 || preA.WireSource(1) != 5)
            throw new AssertionError("wire shape and external seed");
        codes[0] = 0; codes[1] = 0;
        if (!electricalA.Calculate(codes, input, zero, zero) || electricalA.Connects(0, 2)
            || electricalA.WeakAt(0, 2) != 0 || electricalA.StrongAt(0, 2) != 0
            || !preA.Calculate(electricalA, geometry) || preA.WirePoints(1) != 0 || preA.WireSource(1) != 0)
            throw new AssertionError("stale electrical or wire columns");
    }

    private static void geometryOwnership() {
        var a = new BoardGeometry();
        var b = new BoardGeometry();
        int[] indices = {1, 3, 18};
        if (!a.Replace(4, indices) || a.Count() != 3 || a.Above(0, 2) != 2 || a.Below(2, 3) != 0
            || a.Rank(18) != 2 || a.Rank(2) != -1)
            throw new AssertionError("sparse slope through air");
        indices[0] = 0;
        if (a.Index(0) != 1 || a.Rank(1) != 0) throw new AssertionError("borrowed geometry aliased");
        if (a.Replace(3, new int[] {1}) || a.Replace(4, new int[] {1, 1})
            || a.Replace(4, new int[] {2, 64}) || a.Count() != 3 || a.Index(0) != 1 || a.Above(0, 2) != 2)
            throw new AssertionError("invalid replacement changed geometry");
        if (!b.Replace(4, new int[] {0, 1}) || b.Neighbor(0, 2) != 1
            || !a.Replace(4, new int[] {3, 4}) || a.Neighbor(0, 2) != -1 || b.Neighbor(0, 2) != 1
            || a.Count() != 2 || a.Rank(18) != -1 || a.Above(0, 2) != -1)
            throw new AssertionError("geometry independence, resize or wrap failure");
    }

    private static void sharedWireRules() {
        for (int turns = 0; turns < 16; turns++) {
            int mask = turns == 0 ? 15 : Integer.bitCount(turns) == 1
                ? ((turns & 3) != 0 ? 3 : 12) : turns;
            if (new WireShape(turns).Points() != (mask | 32))
                throw new AssertionError("wire shape " + turns);
        }
        for (int power = 0; power < 16; power++) {
            for (int points = 0; points < 64; points++) {
                var signal = new WireSignal(power, points);
                for (int face = 0; face < 6; face++) {
                    int expected = (points / (1 << face)) % 2 == 1 ? power : 0;
                    if (signal.Toward(face) != expected)
                        throw new AssertionError("wire signal " + power + ":" + points + ":" + face);
                }
            }
        }
        System.out.println("16 wire shapes and 6144 directional signals: exact shared rules");
    }

    public static void main(String[] args) throws Exception {
        sharedWireRules();
        geometryOwnership();
        receptionOwnership();
        System.out.printf("%d native cell-state cases: exact kind, connection and directional emissions%n", cells(args[0]));
        phases(args[1]);
    }
}
