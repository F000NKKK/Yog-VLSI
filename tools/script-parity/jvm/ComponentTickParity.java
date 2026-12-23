package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Evolves independent JVM state across all ticks, never replacing it with native output. */
public final class ComponentTickParity {
    private static final String[] FIELDS = {"block", "power", "strong", "weak", "timer", "port", "watched", "points"};

    private static int[] array(ByteBuffer in, int n) {
        int[] values = new int[n];
        for (int i = 0; i < n; i++) values[i] = in.getInt();
        return values;
    }

    static final class State {
        final int[] indices, codes;
        final RedstoneWorkspace workspace = new RedstoneWorkspace();

        State(ByteBuffer data, int size, int count) {
            indices = array(data, count);
            int[] packed = array(data, count * FIELDS.length);
            codes = new int[count];
            for (int i = 0; i < count; i++) codes[i] = packed[i * FIELDS.length];
            if (!workspace.Initialize(size, indices, packed))
                throw new AssertionError("production workspace rejected supported circuit");
            if (!Arrays.equals(packed, workspace.Snapshot()))
                throw new AssertionError("initial state mismatch");
        }

        void setPortInput(int rank, int power) {
            if (!workspace.SetPortInput(indices[rank], power))
                throw new AssertionError("invalid input port");
        }

        void tick() {
            if (!workspace.Step()) throw new AssertionError("production workspace failed step");
        }

        long assertState(ByteBuffer expected, int scenario, int tick) {
            int[] actual = workspace.Snapshot();
            for (int i = 0; i < indices.length; i++) {
                for (int field = 0; field < FIELDS.length; field++) {
                    int current = actual[i * FIELDS.length + field];
                    int value = expected.getInt();
                    if (current != value) throw new AssertionError("scenario " + scenario + " tick " + tick
                        + " packed cell " + indices[i] + " field " + FIELDS[field] + ": expected " + value + ", got " + current);
                }
            }
            return (long) indices.length * FIELDS.length;
        }
    }

    private static void validateWorkspaceOwnership() {
        var vm = new RedstoneWorkspace();
        if (vm.Step() || vm.SetPortInput(0, 15)) throw new AssertionError("uninitialized workspace accepted input");
        int[] indices = {0, 1};
        int[] state = {23,0,0,0,0,0,0,0, 279,0,0,0,0,0,0,0};
        if (!vm.Initialize(4, indices, state)) throw new AssertionError("valid initialization rejected");
        int[] before = vm.Snapshot();
        indices[0] = 63;
        state[0] = 18;
        if (!Arrays.equals(before, vm.Snapshot())) throw new AssertionError("caller state aliased");
        if (vm.Initialize(4, new int[]{0}, new int[]{18,0,0,0,0,0,0,0}))
            throw new AssertionError("piston accepted");
        if (vm.Initialize(4, new int[]{1,1}, before))
            throw new AssertionError("duplicate cell accepted");
        if (!Arrays.equals(before, vm.Snapshot())) throw new AssertionError("invalid initialization mutated VM");
        if (!vm.SetPortInput(0, 15) || vm.SetPortInput(1, 15) || vm.SetPortInput(0, 16))
            throw new AssertionError("input port validation");
        if (!vm.Step() || vm.PortOutput(1) != 15) throw new AssertionError("output port");
        int[] detached = vm.Snapshot();
        detached[1] = -1;
        if (vm.Snapshot()[1] == -1) throw new AssertionError("snapshot aliased");

        var other = new RedstoneWorkspace();
        if (!other.Initialize(4, new int[]{0, 1}, before) || !other.Step() || other.PortOutput(1) != 0)
            throw new AssertionError("second workspace inherited input");
        int[] otherState = other.Snapshot();
        int[] resized = {23,0,0,0,0,0,0,0, 3,0,0,0,0,0,0,0, 279,0,0,0,0,0,0,0};
        if (!vm.Initialize(4, new int[]{0, 1, 2}, resized) || !vm.Step()
            || vm.Snapshot().length != resized.length || vm.PortOutput(2) != 0
            || !Arrays.equals(otherState, other.Snapshot()))
            throw new AssertionError("topology replacement did not establish independent phase columns");
    }

    public static void main(String[] args) throws Exception {
        validateWorkspaceOwnership();
        ByteBuffer data = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        if (data.getInt() != 0x4b495456 || data.getInt() != 1) throw new IllegalArgumentException("unexpected tick fixture");
        int scenarios = 0, ticks = 0;
        long fields = 0;
        while (data.hasRemaining()) {
            int count = data.getInt(), size = data.getInt(), steps = data.getInt();
            State vm = new State(data, size, count);
            for (int tick = 1; tick <= steps; tick++) {
                int events = data.getInt();
                for (int i = 0; i < events; i++) vm.setPortInput(data.getInt(), data.getInt());
                vm.tick();
                fields += vm.assertState(data, scenarios, tick);
                ticks++;
            }
            scenarios++;
        }
        System.out.printf("%d independent native/JVM circuits, %d sequential ticks, %d exact cell-state fields%n", scenarios, ticks, fields);
    }
}
