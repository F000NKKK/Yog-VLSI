package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.CellStateScript.CellState;
import vlsi.parity.CellBoardScript.CellBoard;
import vlsi.parity.PistonMotionFixtureScript.PistonMotionFixture;

/** Exact native cell-state comparison after each applied piston command. */
public final class PistonMotionParity {
    private static void equal(int expected, int actual, String label) {
        if (expected != actual) throw new AssertionError(label + ": " + expected + " != " + actual);
    }

    private record Board(int[] indices, int[] state) {
        static Board read(ByteBuffer data) {
            int count = data.getInt();
            int[] indices = new int[count], state = new int[count * 8];
            for (int i = 0; i < count; i++) {
                indices[i] = data.getInt();
                for (int field = 0; field < 8; field++) state[i * 8 + field] = data.getInt();
            }
            return new Board(indices, state);
        }

        void verify(PistonMotionFixture motion, String label) {
            equal(indices.length, motion.Count(), label + " cell count");
            for (int i = 0; i < indices.length; i++) {
                equal(indices[i], motion.Index(i), label + " index " + i);
                CellState c = motion.At(indices[i]);
                int[] actual = {c.Code(), c.Power(), c.Strong(), c.Weak(), c.Timer(), c.Port(), c.Watched(), c.Points()};
                for (int field = 0; field < 8; field++)
                    equal(state[i * 8 + field], actual[field], label + " cell " + indices[i] + " field " + field);
            }
        }
    }

    private static void rollback() {
        var board = new CellBoard();
        int[] cells = {0, 1};
        int[] state = {18, 1, 2, 3, 4, 5, Integer.MIN_VALUE, 6, 1, 7, 8, 9, 10, 11, -1, 12};
        if (!board.Initialize(4, cells, state)) throw new AssertionError("initial board");
        var first = board.At(0);
        board.Stage(0, new CellState(0, 0, 0, 0, 0, 0, 0, 0));
        board.Stage(64, first);
        if (board.Commit()) throw new AssertionError("out-of-board write accepted");
        equal(2, board.Count(), "rollback count");
        if (!first.equals(board.At(0))) throw new AssertionError("partial edit escaped");
        board.Stage(0, new CellState(0, 0, 0, 0, 0, 0, 0, 0));
        board.Stage(2, first);
        if (!board.Commit()) throw new AssertionError("valid transaction rejected after rollback");
        equal(1, board.Index(0), "sorted first");
        equal(2, board.Index(1), "sorted second");
        if (!first.equals(board.At(2))) throw new AssertionError("moved fields lost");
        equal(0, board.CodeAt(0), "source cleared");
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x544f4d56 || data.getInt() != 1)
            throw new IllegalArgumentException("unexpected motion fixture");
        rollback();
        var motion = new PistonMotionFixture();
        int cases = 0, extended = 0, blocked = 0, retracted = 0;
        long checked = 0;
        while (data.hasRemaining()) {
            int size = data.getInt(), piston = data.getInt(), retract = data.getInt();
            Board before = Board.read(data), after = Board.read(data);
            if (!motion.Initialize(size, before.indices(), before.state()))
                throw new AssertionError("invalid native board " + cases);
            before.verify(motion, "before " + cases);
            boolean status = retract != 0 ? motion.Retract(piston) : motion.Extend(piston);
            after.verify(motion, "after " + cases);
            boolean actualExtended = (motion.At(piston).Code() / 8192) % 2 == 1;
            if (retract != 0) {
                if (!status || actualExtended) throw new AssertionError("retraction failed " + cases);
                retracted++;
            } else if (actualExtended) {
                if (!status) throw new AssertionError("extended but rejected " + cases);
                extended++;
            } else {
                if (status) throw new AssertionError("blocked but accepted " + cases);
                blocked++;
            }
            checked += (long) (before.indices().length + after.indices().length) * 8;
            cases++;
        }
        if (extended == 0 || blocked == 0 || retracted == 0) throw new AssertionError("fixture coverage");
        System.out.printf("%d native motion cases: %d extended, %d blocked, %d retracted; %d exact cell-state fields%n",
            cases, extended, blocked, retracted, checked);
    }
}
