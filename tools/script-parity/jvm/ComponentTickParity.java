package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;
import vlsi.parity.ComponentTickScript.ComponentTick;
import vlsi.parity.CellBoardScript.CellBoard;
import vlsi.parity.CellColumnsScript.CellColumns;
import vlsi.parity.BoardGeometryScript.BoardGeometry;
import vlsi.parity.CellElectricalScript.CellElectrical;
import vlsi.parity.PowerBeforeWireScript.PowerBeforeWire;
import vlsi.parity.PowerReceptionScript.PowerReception;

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

    private static void validateBoardColumnOwnership() {
        var board = new CellBoard();
        int[] state = {23,0,0,0,0,0,0,0, 279,0,0,0,0,0,0,0};
        if (!board.Initialize(4, new int[] {0, 1}, state)) throw new AssertionError("board initialization");
        var columns = board.Columns();
        if (board.ReplaceColumns(new CellColumns(1)) || board.Columns() != columns)
            throw new AssertionError("column replacement changed geometry shape");
        int[] invalid = state.clone();
        invalid[0] = 4;
        invalid[1] = 5;
        invalid[15] = 64;
        if (columns.Import(invalid) || !Arrays.equals(columns.Snapshot(), state))
            throw new AssertionError("invalid import partially changed owned columns");
        int[] detached = columns.Snapshot();
        detached[0] = 3;
        if (columns.Snapshot()[0] != 23) throw new AssertionError("column snapshot aliases board");
        var indices = board.SnapshotIndices();
        indices[0] = 2;
        if (board.Index(0) != 0) throw new AssertionError("geometry snapshot aliases board");
    }

    private static void validateSynchronousStaging() {
        // Observer rank zero sees a lamp whose reader result is staged later
        // in rank order, fed by the source at rank two.
        int[] codes = {12 + 2 * 256, 7, 9 + 256 + 3 * 512};
        int[] powers = {0, 0, 15}, zero = new int[3];
        var geometry = new BoardGeometry();
        if (!geometry.Replace(4, new int[] {0, 1, 2})) throw new AssertionError("fixture geometry");
        var electrical = new CellElectrical(3);
        var before = new PowerBeforeWire(3);
        var reception = new PowerReception(3);
        var phase = new ComponentTick(3);
        if (!electrical.Calculate(codes, powers, zero, zero)
            || !before.Calculate(electrical, geometry)
            || !reception.Calculate(electrical, geometry, before, powers)
            || !phase.Calculate(codes, powers, zero, zero, electrical, geometry, before, reception, 2))
            throw new AssertionError("synchronous phase rejected input");
        int fingerprint = (7 * -1640531527) ^ (15 * 16777216);
        if (phase.NextPower(0) != 15 || phase.NextPower(1) != 15 || phase.NextWatched(0) != fingerprint
            || !Arrays.equals(powers, new int[] {0, 0, 15}))
            throw new AssertionError("observer must see all reader results without mutating input");

        var other = new ComponentTick(3);
        if (!electrical.Calculate(codes, zero, zero, zero) || !before.Calculate(electrical, geometry)
            || !reception.Calculate(electrical, geometry, before, zero)
            || !other.Calculate(codes, zero, zero, zero, electrical, geometry, before, reception, 1)
            || other.NextPower(0) != 0 || other.NextPower(1) != 0
            || phase.NextPower(0) != 15 || phase.NextPower(1) != 15)
            throw new AssertionError("staging shared across boards");
        if (phase.Calculate(codes, zero, zero, new int[0], electrical, geometry, before, reception, 2)
            || phase.NextPower(0) != 15 || phase.NextWatched(0) != fingerprint)
            throw new AssertionError("malformed input modified staged state");
        if (phase.CalculateInventory(codes, zero, zero, zero, electrical, geometry, before, reception, 2, new int[1])
            || phase.NextPower(0) != 15 || phase.NextWatched(0) != fingerprint)
            throw new AssertionError("invalid inventory column modified staged state");
        if (!phase.Calculate(codes, zero, zero, zero, electrical, geometry, before, reception, 1)
            || phase.NextPower(0) != 0 || phase.NextPower(1) != 0)
            throw new AssertionError("stale staged state survived next tick");
    }

    private static void validateSignedComparatorInputs() {
        // The ordinary electrical columns validate 0..15, but the public
        // component phase also accepts caller-supplied signed inventory
        // samples and a separate reader column. Preserve its JVM overflow
        // behavior for these historically accepted inputs.
        int[] codes = {3, 6 + 256, 3};
        int[] zero = {0, 0, 0};
        var geometry = new BoardGeometry();
        if (!geometry.Replace(4, new int[] {0, 1, 2})) throw new AssertionError("comparator fixture geometry");
        var electrical = new CellElectrical(3);
        var before = new PowerBeforeWire(3);
        var reception = new PowerReception(3);
        var phase = new ComponentTick(3);
        if (!electrical.Calculate(codes, zero, zero, zero)
            || !before.Calculate(electrical, geometry)
            || !reception.Calculate(electrical, geometry, before, zero))
            throw new AssertionError("comparator fixture columns");
        int[] extremes = {Integer.MIN_VALUE, Integer.MIN_VALUE + 1, -256, -1, 0, 1, 15, 255, Integer.MAX_VALUE - 1, Integer.MAX_VALUE};
        for (int back : extremes) for (int side : extremes) {
            var inventory = new int[] {0, back, 0};
            var powers = new int[] {side, 0, side};
            if (!phase.CalculateInventory(codes, powers, zero, zero, electrical, geometry, before, reception, 2, inventory)
                || phase.NextPower(1) != Math.max(0, back - side))
                throw new AssertionError("signed comparator " + back + ":" + side + " expected "
                    + Math.max(0, back - side) + " actual " + phase.NextPower(1));
        }
    }

    private static void validateSharedRepeater() {
        var state = new RepeaterStateScript.RepeaterState(0, 0);
        int[] timers = {Integer.MIN_VALUE, Integer.MIN_VALUE + 1, -256, -1, 0, 1, 2, 255, Integer.MAX_VALUE};
        int[] delays = {0, 1, 2, 4, 255};
        for (int power = 0; power <= 15; power++) for (int timer : timers) {
            state.Restore(power, timer);
            state.Lock();
            if (state.Power() != power || state.Timer() != 0)
                throw new AssertionError("locked repeater");
            for (int configuredDelay : delays) for (boolean input : new boolean[]{false, true}) {
                int delay = Math.max(1, configuredDelay);
                int expectedPower = power, expectedTimer = timer;
                boolean on = power > 0;
                // Independent former JVM transition, including signed timers.
                if (expectedTimer == 0 && input != on) expectedTimer = delay;
                if (expectedTimer != 0 && --expectedTimer <= 0) {
                    if (on && !input) expectedPower = 0;
                    else if (!on) {
                        expectedPower = 15;
                        if (!input) expectedTimer = delay;
                    }
                }
                state.Restore(power, timer);
                state.Advance(input, delay, 15);
                if (state.Power() != expectedPower || state.Timer() != expectedTimer)
                    throw new AssertionError("repeater " + power + ":" + timer + ":" + configuredDelay + ":" + input);
            }
        }
    }

    private static void validateSharedObserverFingerprint() {
        int[] words = {0, 1, -1, Integer.MIN_VALUE, Integer.MAX_VALUE,
            0x12345678, 0x80000001, 0x7f000000};
        int[] powers = {Integer.MIN_VALUE, -257, -1, 256, 257, Integer.MAX_VALUE};
        int checked = 0;
        for (int low : words) for (int high : words) {
            for (int power = 0; power <= 255; power++) {
                assertObserverFingerprint(low, high, power);
                checked++;
            }
            for (int power : powers) {
                assertObserverFingerprint(low, high, power);
                checked++;
            }
        }
        System.out.printf("%d observer fingerprints: exact wrapped words and power%n", checked);
    }

    private static void assertObserverFingerprint(int low, int high, int power) {
        int expected = ((low ^ high) * -1640531527) ^ (power * 16777216);
        var fingerprint = new ObserverFingerprintScript.ObserverFingerprint(low, high, power);
        if (fingerprint.Encode() != expected)
            throw new AssertionError("observer fingerprint " + low + ":" + high + ":" + power);
    }

    private static void sharedComponentRules() {
        for (int back = 0; back < 256; back++) {
            for (int side = 0; side < 256; side++) {
                var rule = new ComparatorSignalScript.ComparatorSignal(back, side);
                if (rule.Compare() != (back >= side ? back : 0)
                    || rule.Subtract() != Math.max(0, back - side))
                    throw new AssertionError("comparator " + back + ":" + side);
            }
        }
        for (int timer = 0; timer < 256; timer++) {
            for (boolean triggered : new boolean[]{false, true}) {
                for (boolean powered : new boolean[]{false, true}) {
                    var rule = new DropperTransitionScript.DropperTransition(triggered, powered, timer);
                    if (rule.NextTimer(2) != (powered && !triggered ? 2 : timer))
                        throw new AssertionError("dropper");
                }
            }
        }
        int[] fingerprints = {0, 1, -1, Integer.MIN_VALUE, Integer.MAX_VALUE, 0x12345678};
        for (int before : fingerprints) for (int after : fingerprints)
            for (int power = 0; power < 256; power++) for (boolean initialized : new boolean[]{false, true}) {
                var rule = new ObserverTransitionScript.ObserverTransition(before, after, power);
                if (rule.NextPower(initialized, 15) != (initialized && before != after && power == 0 ? 15 : 0))
                    throw new AssertionError("observer");
            }
        System.out.println("65536 comparator, 1024 dropper and 18432 observer decisions: exact shared rules");
    }

    public static void main(String[] args) throws Exception {
        sharedComponentRules();
        validateSharedObserverFingerprint();
        validateSharedRepeater();
        validateSignedComparatorInputs();
        validateWorkspaceOwnership();
        validateBoardColumnOwnership();
        validateSynchronousStaging();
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
