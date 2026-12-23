package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.WireTopologyScript.WireWorkspace;
import vlsi.parity.WireTopologyScript.WireTopologyFixture;
import vlsi.parity.WireTopologyScript.BoardGeometry;
import vlsi.parity.WireTopologyScript.CellElectrical;

/** Compare native and JVM topology, then run the same source levels through the JVM workspace. */
public final class WireTopologyParity {
    private static int[] array(ByteBuffer buffer, int length) {
        int[] values = new int[length];
        for (int i = 0; i < length; i++) values[i] = buffer.getInt();
        return values;
    }

    private static void equal(int[] expected, int[] actual, String label) {
        if (!Arrays.equals(expected, actual)) throw new AssertionError(label + ": differing entry " + Arrays.mismatch(expected, actual));
    }

    private static void ownership() {
        var geometry = new BoardGeometry();
        var electrical = new CellElectrical(2);
        int[] cells = {0, 1};
        int[] codes = {3, 3};
        int[] zero = {0, 0};
        var workspace = new WireWorkspace();
        if (!geometry.Replace(2, cells) || !electrical.Calculate(codes, zero, zero, zero)
            || !workspace.Initialize(geometry, electrical) || !workspace.Settle(new int[] {15, 0}))
            throw new AssertionError("initial graph rejected");
        equal(new int[] {15, 14}, workspace.Snapshot(), "initial power");
        // Mutating or replacing the input model cannot alter the owned CSR.
        cells[0] = 7;
        if (!geometry.Replace(2, new int[] {7})) throw new AssertionError("new geometry rejected");
        if (workspace.Initialize(geometry, electrical)) throw new AssertionError("accepted mismatched model");
        if (!workspace.Settle(new int[] {0, 15})) throw new AssertionError("old graph lost");
        equal(new int[] {14, 15}, workspace.Snapshot(), "detached graph and failed replacement");
        var empty = new CellElectrical(0);
        if (!geometry.Replace(2, new int[0]) || !workspace.Initialize(geometry, empty)
            || workspace.Count() != 0 || !workspace.Settle(new int[0]))
            throw new AssertionError("empty replacement rejected");
        equal(new int[0], workspace.Snapshot(), "empty graph");
    }

    public static void main(String[] args) throws Exception {
        ownership();
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x4c505456 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected topology fixture");
        var power = WireParity.read(Path.of(args[1]));
        var workspace = new WireWorkspace();
        int[] oldGraph = null;
        int cases = 0, joined = 0;
        long wireCount = 0, edgeCount = 0, levels = 0;
        while (data.hasRemaining()) {
            int size = data.getInt(), cellCount = data.getInt(), expectedLength = data.getInt();
            int[] cells = array(data, cellCount), kinds = array(data, cellCount);
            int[] expected = array(data, expectedLength);
            var geometry = new BoardGeometry();
            if (!geometry.Replace(size, cells)) throw new AssertionError("rejected native geometry");
            var electrical = new CellElectrical(cellCount);
            int[] codes = new int[cellCount], zero = new int[cellCount];
            for (int i = 0; i < cellCount; i++) {
                if (kinds[i] != 1 && kinds[i] != 2) throw new AssertionError("bad native kind");
                codes[i] = kinds[i] == 1 ? 3 : 1;
            }
            if (!electrical.Calculate(codes, zero, zero, zero)) throw new AssertionError("rejected native cells");
            int[] actual = WireTopologyFixture.BuildTopology(geometry, electrical);
            equal(expected, actual, "native topology " + cases);
            int wires = actual[0], edges = actual[1];
            wireCount += wires;
            edgeCount += edges;
            if (cases < power.size()) {
                var snapshot = power.get(cases);
                int[] offsets = Arrays.copyOfRange(actual, wires + 2, wires * 2 + 3);
                int[] links = Arrays.copyOfRange(actual, wires * 2 + 3, actual.length);
                // The sources were sampled by native cells, in the same sorted wire order.
                equal(snapshot.offsets(), offsets, "joined offsets " + cases);
                equal(snapshot.links(), links, "joined edges " + cases);
                if (!Arrays.equals(oldGraph, actual)) {
                    if (!workspace.Initialize(geometry, electrical)) throw new AssertionError("rejected native topology");
                    if (workspace.Count() != wires) throw new AssertionError("wrong wire count");
                    for (int w = 0; w < wires; w++) {
                        if (geometry.Index(workspace.CellRank(w)) != actual[2 + w]) throw new AssertionError("wrong cell rank");
                    }
                    oldGraph = actual;
                }
                if (!workspace.Settle(snapshot.sources())) throw new AssertionError("rejected native sources");
                equal(snapshot.expected(), workspace.Snapshot(), "joined wire powers " + cases);
                levels += wires;
                joined++;
            }
            cases++;
        }
        if (joined != power.size()) throw new AssertionError("missing joined snapshots");
        System.out.printf("%d native topologies, %d wires, %d directed edges: exact JVM graph match; %d joined snapshots, %d wire levels exact%n", cases, wireCount, edgeCount, joined, levels);
    }
}
