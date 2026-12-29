package vlsi.parity;

public final class BoardWireRoutingParity {
    public static void main(String[] args) {
        var routing = new BoardWireRoutingScript.BoardWireRouting();
        long queries = 0;
        for (int count = 0; count <= 128; count++) {
            for (int first = -1; first < count; first++) {
                final int winner = first;
                int[] reads = {0};
                long result = routing.FindDriver(count, index -> {
                    if (index != reads[0]++) throw new AssertionError("lookup order");
                    return winner >= 0 && index >= winner;
                });
                int expectedReads = winner < 0 ? count : winner + 1;
                if (result != winner || reads[0] != expectedReads) {
                    throw new AssertionError("driver selection");
                }
                for (boolean lifted : new boolean[]{false, true}) {
                    for (boolean sameSink : new boolean[]{false, true}) {
                        reads[0] = 0;
                        int plan = routing.Plan(lifted, sameSink, count, index -> {
                            if (index != reads[0]++) throw new AssertionError("lift order");
                            return winner >= 0 && index >= winner;
                        });
                        int expectedPlan = !lifted ? 2 : winner < 0 ? 0 : sameSink ? 1 : 2;
                        if (plan != expectedPlan || reads[0] != (lifted ? expectedReads : 0)) {
                            throw new AssertionError("invalid edit");
                        }
                        queries++;
                    }
                }
            }
        }
        for (int flags = 0; flags < 32; flags++) {
            boolean oldSink = (flags & 1) != 0;
            boolean newSink = (flags & 2) != 0;
            boolean output = (flags & 4) != 0;
            boolean input = (flags & 8) != 0;
            boolean face = (flags & 16) != 0;
            if (routing.Preserves(oldSink, newSink, output, input, face)
                    != !(oldSink || newSink || (output && input && face))) {
                throw new AssertionError("wire retention");
            }
        }
        System.out.println("BoardWireRouting parity: " + queries + " edit plans and 32 retention masks");
    }
}
