package vlsi.parity;

import java.util.ArrayList;
import java.util.List;

public final class BoardBusTopologyParity {
    private record Sample(int channel, long wire) {}

    public static void main(String[] args) {
        var topology = new BoardBusTopologyScript.BoardBusTopology();
        long checks = 0;
        long samples = 0;
        for (int channels : new int[]{0, 1, 32, 64, 96, 128, 192, 256, 65535}) {
            for (int number : new int[]{-1, 0, 1, 2, 32, 33, channels - 1, channels, channels + 1, 65535, 65536}) {
                for (boolean present : new boolean[]{false, true}) {
                    int expected = present && number >= 1 && number <= channels ? number - 1 : -1;
                    if (BoardBusTopologyScript.BoardBusTopology.PhysicalIndex(present, channels, number) != expected)
                        throw new AssertionError("physical range");
                    if (BoardBusTopologyScript.BoardBusTopology.NestedIndex(number) != (number >= 1 && number <= 65535 ? number - 1 : -1))
                        throw new AssertionError("nested range");
                    checks += 2;
                }
            }
            for (int rows : new int[]{-1, 0, 1, 4, channels - 1, channels, channels + 1, 65535}) {
                int visible = channels <= 0 ? 0 : Math.min(Math.max(rows, 1), channels);
                if (BoardBusTopologyScript.BoardBusTopology.VisibleRows(rows, channels) != visible)
                    throw new AssertionError("visible rows");
                checks++;
                int[] wires = {0, 1, 1, 2, 32, 33, 255, 256, 257, -1, 65535, 65536, channels, channels + 1};
                List<Sample> expected = new ArrayList<>();
                for (int i = 0; i < visible; i++) expected.add(new Sample(i, -1));
                for (int i = 0; i < wires.length; i++) if (wires[i] >= 1 && wires[i] <= channels)
                    expected.add(new Sample(wires[i] - 1, i));
                List<Sample> actual = new ArrayList<>();
                int[] reads = {0};
                topology.Sample(rows, channels, wires.length,
                    wire -> { if (wire != reads[0]++) throw new AssertionError("wire read order"); return wires[(int)(long)wire]; },
                    (channel, wire) -> actual.add(new Sample(channel, wire)));
                if (reads[0] != wires.length || !expected.equals(actual)) throw new AssertionError("sample sequence");
                samples += actual.size();
            }
        }
        for (int tier : new int[]{8, 16, 24, 32, 48, 64}) for (int capacity : new int[]{1, 32, 256}) {
            if (BoardBusTopologyScript.BoardBusTopology.Channels(tier, capacity) != Math.min(tier * 4, capacity))
                throw new AssertionError("tier capacity");
            checks++;
        }
        System.out.println("BoardBusTopology parity: " + checks + " range decisions, " + samples + " ordered samples");
    }
}
