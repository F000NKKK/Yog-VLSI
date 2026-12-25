import vlsi.parity.GraphWireIndexScript.GraphWireIndex;

public final class GraphWireIndexProbe {
    private static int verify(GraphWireIndex model, int[] slots) {
        model.Rebuild(slots);
        int offset = 0;
        for (int slot = 0; slot < 256; slot++) {
            if (model.Start(slot) != offset) throw new AssertionError("start " + slot);
            for (int rank = 0; rank < slots.length; rank++) {
                if (slots[rank] == slot && model.get_Item(offset++) != rank)
                    throw new AssertionError("rank " + rank);
            }
            if (model.End(slot) != offset) throw new AssertionError("end " + slot);
        }
        return offset;
    }

    public static void main(String[] args) {
        var model = new GraphWireIndex();
        int random = 0x53a18814;
        int cases = 0, ranks = 0;
        for (int count : new int[]{0, 1, 16, 256, 4096}) {
            int[] from = new int[count], to = new int[count];
            for (int rank = 0; rank < count; rank++) {
                random = random * 1664525 + 1013904223;
                from[rank] = rank % 7 == 0 ? -1 : random >>> 24;
                random = random * 1664525 + 1013904223;
                to[rank] = rank % 5 == 0 ? -1 : random >>> 24;
            }
            ranks += verify(model, from) + verify(model, to);
            cases += 2;
        }
        ranks += verify(model, new int[]{255, -1, 0, 255, 256, -2, 0});
        ranks += verify(model, new int[]{-1, 17, -1});
        ranks += verify(model, new int[0]);
        System.out.println("PASS: " + (cases + 3) + " indexes, " + ranks + " ordered ranks, " + ((cases+3)*512) + " range boundaries");
    }
}
