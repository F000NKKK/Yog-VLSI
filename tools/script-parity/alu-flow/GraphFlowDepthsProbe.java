import java.util.ArrayList;
import java.util.HashMap;
import vlsi.parity.GraphFlowDepthsScript.GraphFlowDepths;

public final class GraphFlowDepthsProbe {
    private static HashMap<Integer, Integer> reference(int[] slots, int[] links) {
        var depths = new HashMap<Integer, Integer>();
        for (int slot : slots) depths.put(slot, 0);
        for (int pass = 0; pass < slots.length; pass++) {
            boolean changed = false;
            for (int offset = 0; offset < links.length; offset += 2) {
                int from = links[offset], to = links[offset + 1];
                int candidate = depths.getOrDefault(from, 0) + 1;
                Integer old = depths.get(to);
                if (from != to && old != null && old < candidate && candidate < slots.length) {
                    depths.put(to, candidate);
                    changed = true;
                }
            }
            if (!changed) break;
        }
        return depths;
    }

    private static void verify(GraphFlowDepths model, int[] slots, int[] links) {
        var expected = reference(slots, links);
        int maximum = expected.values().stream().mapToInt(Integer::intValue).max().orElse(0);
        model.Calculate(slots, links);
        if (model.Maximum() != maximum) throw new AssertionError("maximum");
        for (int slot = 0; slot < 256; slot++) {
            int depth = model.get_Item(slot);
            if (depth != expected.getOrDefault(slot, -1)) throw new AssertionError("slot " + slot);
        }
    }

    private static void link(ArrayList<Integer> links, int from, int to) {
        links.add(from);
        links.add(to);
    }

    public static void main(String[] args) {
        var model = new GraphFlowDepths();
        int random = 0x97b112de;
        int cases = 0;
        for (int count : new int[]{0, 1, 4, 16, 64, 256}) {
            for (int sample = 0; sample < 24; sample++) {
                int[] slots = new int[count + (sample % 3 == 0 && count != 0 ? 1 : 0)];
                for (int i = 0; i < count; i++) slots[i] = (i * 17 + sample * 3) & 255;
                if (slots.length > count) slots[count] = slots[0];
                var links = new ArrayList<Integer>();
                for (int i = 1; i < slots.length; i++) link(links, slots[i-1], slots[i]);
                if (slots.length != 0) {
                    link(links, slots[slots.length - 1], slots[0]);
                    link(links, slots[0], slots[0]);
                }
                for (int i = 0; i < count * 3; i++) {
                    random = random * 1664525 + 1013904223;
                    int from = random >>> 24;
                    random = random * 1664525 + 1013904223;
                    link(links, from, random >>> 24);
                }
                int[] edges = links.stream().mapToInt(Integer::intValue).toArray();
                verify(model, slots, edges);
                for (int start = 0, end = edges.length - 2; start < end; start += 2, end -= 2) {
                    int from = edges[start], to = edges[start + 1];
                    edges[start] = edges[end];
                    edges[start + 1] = edges[end + 1];
                    edges[end] = from;
                    edges[end + 1] = to;
                }
                verify(model, slots, edges);
                cases += 2;
            }
        }
        verify(model, new int[0], new int[0]);
        System.out.println("PASS: " + cases + " graph cases, " + (cases * 256) + " depths");
    }
}
