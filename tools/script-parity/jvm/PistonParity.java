package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.BoardGeometryScript.BoardGeometry;
import vlsi.parity.PistonMovementPlannerScript.PistonMovementPlanner;

/** Compare the compiled script planner with native RedstoneVM::plan_move. */
public final class PistonParity {
    private static void equal(int expected, int actual, String label) {
        if (expected != actual) throw new AssertionError(label + ": " + expected + " != " + actual);
    }

    private static void rejected(PistonMovementPlanner planner) {
        equal(0, planner.MoveCount(), "rejected moves");
        equal(0, planner.BreakCount(), "rejected breaks");
        equal(-1, planner.Source(0), "rejected source");
        equal(-1, planner.Destination(0), "rejected destination");
        equal(-1, planner.Broken(0), "rejected broken cell");
    }

    private static void invalidInputs(PistonMovementPlanner planner, BoardGeometry geometry) {
        if (!geometry.Replace(4, new int[] {0, 1})) throw new AssertionError("board");
        int[] codes = {18, 1};
        if (!planner.Plan(geometry, codes, 1, 2, 0)) throw new AssertionError("valid move");
        equal(1, planner.MoveCount(), "initial move");
        if (planner.Plan(geometry, codes, 1, 6, 0)) throw new AssertionError("bad face");
        rejected(planner);
        if (planner.Plan(geometry, new int[1], 1, 2, 0)) throw new AssertionError("bad length");
        rejected(planner);
        if (planner.Plan(geometry, codes, -1, 2, 0)) throw new AssertionError("bad cell");
        rejected(planner);
        if (geometry.Replace(3, new int[] {0})) throw new AssertionError("bad size");
        equal(2, geometry.AdjacentCell(1, 2), "previous geometry");
        equal(-1, geometry.AdjacentCell(3, 2), "no wrap");
        if (!planner.Plan(geometry, codes, 2, 2, 0)) throw new AssertionError("valid air");
        rejected(planner); // valid empty plan has no result entries
        if (!planner.Plan(geometry, codes, 1, 2, 0)) throw new AssertionError("recovery");
        equal(1, planner.MoveCount(), "recovered move");
        equal(1, planner.Source(0), "recovered source");
        equal(2, planner.Destination(0), "recovered destination");
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x53495056 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected piston fixture");
        var geometry = new BoardGeometry();
        var planner = new PistonMovementPlanner();
        invalidInputs(planner, geometry);
        int cases = 0, accepted = 0, rejected = 0, moves = 0, breaks = 0;
        while (data.hasRemaining()) {
            int size = data.getInt(), count = data.getInt(), start = data.getInt();
            int direction = data.getInt(), piston = data.getInt();
            int[] cells = new int[count], codes = new int[count];
            for (int i = 0; i < count; i++) {
                cells[i] = data.getInt();
                codes[i] = data.getInt();
            }
            if (!geometry.Replace(size, cells)) throw new AssertionError("invalid native board");
            int status = data.getInt();
            boolean actual = planner.Plan(geometry, codes, start, direction, piston);
            equal(status, actual ? 1 : 0, "plan " + cases);
            if (actual) {
                int moveCount = data.getInt(), breakCount = data.getInt();
                equal(moveCount, planner.MoveCount(), "move count " + cases);
                equal(breakCount, planner.BreakCount(), "break count " + cases);
                for (int i = 0; i < moveCount; i++) {
                    equal(data.getInt(), planner.Source(i), "source " + cases);
                    equal(data.getInt(), planner.Destination(i), "destination " + cases);
                }
                for (int i = 0; i < breakCount; i++) {
                    equal(data.getInt(), planner.Broken(i), "break " + cases);
                }
                moves += moveCount;
                breaks += breakCount;
                accepted++;
            } else {
                rejected(planner);
                rejected++;
            }
            cases++;
        }
        if (accepted == 0 || rejected == 0 || moves == 0 || breaks == 0) throw new AssertionError("fixture coverage");
        System.out.printf("%d native plans: %d accepted, %d rejected, %d ordered moves, %d ordered breaks exact%n",
            cases, accepted, rejected, moves, breaks);
        System.out.println("invalid inputs, no board wrap, failed replacement and planner reuse passed");
    }
}
