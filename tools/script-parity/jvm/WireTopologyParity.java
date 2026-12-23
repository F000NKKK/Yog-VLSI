package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.WirePropagationScript.WirePropagation;
import vlsi.parity.WirePropagationScript.WireWorkspace;
import vlsi.parity.WireTopologyScript.WireTopology;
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

    public static void main(String[] args) throws Exception {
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
            int[] actual = WireTopology.BuildTopology(geometry, electrical);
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
                    if (!workspace.ReplaceTopology(offsets, links)) throw new AssertionError("rejected native topology");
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
