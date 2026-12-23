package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.ComponentTickScript.CellElectrical;
import vlsi.parity.ComponentTickScript.ComponentTick;
import vlsi.parity.WirePropagationScript.WirePropagation;
import vlsi.parity.WireTopologyScript.WireTopology;

/** Evolves independent JVM state across all ticks, never replacing it with native output. */
public final class ComponentTickParity {
    private static final String[] FIELDS = {"block", "power", "strong", "weak", "timer", "port", "watched", "points"};

    private static int[] array(ByteBuffer in, int n) {
        int[] values = new int[n];
        for (int i = 0; i < n; i++) values[i] = in.getInt();
        return values;
    }

    private static final class State {
        final int[] indices, codes, strong, weak, timers, ports, watched, points, near, slopes;
        int[] powers;
        final int[] wireRanks;
        final WirePropagation.WireWorkspace workspace = new WirePropagation.WireWorkspace();

        State(ByteBuffer data, int size, int count) {
            indices = array(data, count);
            codes = new int[count]; powers = new int[count]; strong = new int[count]; weak = new int[count];
            timers = new int[count]; ports = new int[count]; watched = new int[count]; points = new int[count];
            for (int i = 0; i < count; i++) {
                codes[i] = data.getInt(); powers[i] = data.getInt(); strong[i] = data.getInt(); weak[i] = data.getInt();
                timers[i] = data.getInt(); ports[i] = data.getInt(); watched[i] = data.getInt(); points[i] = data.getInt();
            }
            int[] geometry = WireTopology.BuildNeighborhood(size, indices);
            if (geometry.length != count * 14) throw new AssertionError("invalid geometry");
            near = Arrays.copyOfRange(geometry, 0, count * 6);
            slopes = Arrays.copyOfRange(geometry, count * 6, geometry.length);
            int[] electrical = CellElectrical.Electrical(codes, powers, ports, watched);
            int[] relevant = new int[count], kinds = new int[count], ranks = new int[count];
            int included = 0, wires = 0;
            for (int i = 0; i < count; i++) {
                int kind = electrical[i * 4];
                if (kind != 0) { relevant[included] = indices[i]; kinds[included++] = kind; }
                if (kind == 1) ranks[wires++] = i;
            }
            wireRanks = Arrays.copyOf(ranks, wires);
            int[] graph = WireTopology.BuildTopology(size, Arrays.copyOf(relevant, included), Arrays.copyOf(kinds, included));
            if (graph[0] != wires) throw new AssertionError("wire count");
            for (int w = 0; w < wires; w++) if (graph[w + 2] != indices[wireRanks[w]]) throw new AssertionError("wire order");
            if (!workspace.ReplaceTopology(Arrays.copyOfRange(graph, wires + 2, wires * 2 + 3), Arrays.copyOfRange(graph, wires * 2 + 3, graph.length)))
                throw new AssertionError("invalid topology");
        }

        void tick(int tick) {
            int[] electrical = CellElectrical.Electrical(codes, powers, ports, watched);
            int[] before = CellElectrical.BeforeWire(electrical, near, slopes);
            int[] seeds = new int[wireRanks.length];
            for (int w = 0; w < wireRanks.length; w++) seeds[w] = before[wireRanks[w] * 3 + 2];
            if (!workspace.Settle(seeds)) throw new AssertionError("invalid wire sources");
            for (int w = 0; w < wireRanks.length; w++) powers[wireRanks[w]] = workspace.Level(w);
            int[] after = CellElectrical.AfterWire(electrical, near, before, powers);
            for (int i = 0; i < codes.length; i++) {
                points[i] = before[i * 3]; strong[i] = before[i * 3 + 1]; weak[i] = after[i * 2];
            }
            powers = ComponentTick.ReadOutputs(codes, powers, after);
            int[] next = ComponentTick.Decide(codes, powers, timers, watched, electrical, near, before, after, tick);
            for (int i = 0; i < codes.length; i++) {
                codes[i] = next[i * 4]; powers[i] = next[i * 4 + 1]; timers[i] = next[i * 4 + 2]; watched[i] = next[i * 4 + 3];
            }
        }

        long assertState(ByteBuffer expected, int scenario, int tick) {
            for (int i = 0; i < indices.length; i++) {
                int[] actual = {codes[i], powers[i], strong[i], weak[i], timers[i], ports[i], watched[i], points[i]};
                for (int field = 0; field < actual.length; field++) {
                    int value = expected.getInt();
                    if (actual[field] != value) throw new AssertionError("scenario " + scenario + " tick " + tick
                        + " packed cell " + indices[i] + " field " + FIELDS[field] + ": expected " + value + ", got " + actual[field]);
                }
            }
            return (long) indices.length * FIELDS.length;
        }
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x4b495456 || data.getInt() != 1) throw new IllegalArgumentException("unexpected tick fixture");
        int scenarios = 0, ticks = 0;
        long fields = 0;
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt(), steps = data.getInt();
            State vm = new State(data, size, count);
            for (int tick = 1; tick <= steps; tick++) {
                int events = data.getInt();
                for (int i = 0; i < events; i++) vm.ports[data.getInt()] = data.getInt();
                vm.tick(tick);
                fields += vm.assertState(data, scenarios, tick);
                ticks++;
            }
            scenarios++;
        }
        System.out.printf("%d independent native/JVM circuits, %d sequential ticks, %d exact cell-state fields%n", scenarios, ticks, fields);
    }
}
