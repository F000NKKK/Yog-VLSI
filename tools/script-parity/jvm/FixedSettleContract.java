package vlsi.parity;

import java.util.Arrays;
import java.util.Random;
import vlsi.parity.BoardGeometryScript.BoardGeometry;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Scalar fixed-step route, exact output protocol, validation before mutation. */
public final class FixedSettleContract {
    private static final int[] INDICES = {0, 1, 2};
    private static final int[] STATE = {
        23,0,0,0,0,0,0,0, 3,0,0,0,0,0,0,0, 279,0,0,0,0,0,0,0
    };

    private static void require(boolean valid, String label) {
        if (!valid) throw new AssertionError(label);
    }

    private static void staticFrames() {
        var scalar = new RedstoneWorkspace();
        var packet = new RedstoneWorkspace();
        require(scalar.SettleFixedSteps(0) == -1, "uninitialized");
        require(scalar.Initialize(4, INDICES, STATE) && packet.Initialize(4, INDICES, STATE), "initialize");
        require(scalar.SettleFixedSteps(-1) == -1 && !scalar.HasTicked(), "negative budget");
        for (int level : new int[]{0, 15, 1, 8, 0, 15}) {
            require(scalar.SetPortInput(0, level) && packet.SetPortInput(0, level), "input");
            for (int budget : new int[]{0, 1, 1, 16, 0, 3}) {
                int used = scalar.SettleFixedSteps(budget);
                int[] status = packet.SettleBudget(budget);
                require(used >= 0 && status.length == 2 && used == status[0]
                    && (scalar.IsQuiet() ? 1 : 0) == status[1], "scalar status");
                require(scalar.HasTicked() == packet.HasTicked()
                    && Arrays.equals(scalar.Snapshot(), packet.Snapshot()), "scalar state");
                int[] state = scalar.Snapshot();
                int[] checkpoint = scalar.Checkpoint();
                require(checkpoint.length == state.length + 2
                    && checkpoint[0] == (scalar.IsQuiet() ? 1 : 0)
                    && checkpoint[1] == (scalar.HasTicked() ? 1 : 0)
                    && Arrays.equals(state, Arrays.copyOfRange(checkpoint, 2, checkpoint.length)),
                    "detached static checkpoint");
                Arrays.fill(checkpoint, Integer.MIN_VALUE);
                require(Arrays.equals(state, scalar.Snapshot()), "checkpoint alias");
            }
        }
        scalar.Invalidate();
        require(scalar.SettleFixedSteps(1) == -1, "invalidated workspace");
    }

    private static void detachedGeometry() {
        var random = new Random(0x47454f4dL);
        var geometry = new BoardGeometry();
        for (int n = 0; n < 128; n++) {
            int side = 4 << (n % 3);
            int volume = side * side * side;
            var selected = new int[volume];
            int count = 0;
            for (int index = 0; index < volume; index++) {
                if (n == 127 || (n != 0 && random.nextInt(8) == 0)) selected[count++] = index;
            }
            int[] input = Arrays.copyOf(selected, count);
            require(geometry.Replace(side, input) && geometry.Count() == count, "geometry replacement");
            Arrays.fill(input, -1);
            for (int rank = 0; rank < count; rank++) {
                require(geometry.Index(rank) == selected[rank] && geometry.Rank(selected[rank]) == rank,
                    "detached sorted geometry");
            }
            require(!geometry.Replace(side, new int[]{0, 0}) && geometry.Count() == count,
                "invalid geometry replacement");
            for (int rank = 0; rank < count; rank++) {
                require(geometry.Index(rank) == selected[rank], "invalid replacement changed storage");
            }
        }
        System.out.println("Detached geometry: 128 boards, including empty and dense");
    }

    private static void dynamicRefusal() {
        var motion = new RedstoneWorkspace();
        require(motion.InitializeMotion(4, new int[]{0}, new int[]{1,0,0,0,0,0,0,0}), "motion");
        int[] before = motion.CheckpointMotion();
        require(motion.SettleFixedSteps(1) == -1 && Arrays.equals(before, motion.CheckpointMotion()), "motion changed");
        var inventory = new RedstoneWorkspace();
        require(inventory.InitializeInventory(4, new int[]{0}, new int[]{22+2*256,0,0,0,0,0,0,0},
            new int[]{64}, new int[18], 17L), "inventory");
        before = inventory.CheckpointInventory();
        require(inventory.SettleFixedSteps(1) == -1 && Arrays.equals(before, inventory.CheckpointInventory()), "inventory changed");
    }

    public static void main(String[] args) {
        staticFrames();
        detachedGeometry();
        dynamicRefusal();
        System.out.println("Fixed scalar budget and packet contract: PASS");
    }
}
