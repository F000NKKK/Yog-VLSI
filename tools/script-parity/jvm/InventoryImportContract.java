package vlsi.parity;

import java.util.Arrays;
import vlsi.parity.BoardGeometryScript.BoardGeometry;
import vlsi.parity.InventoryStorageScript.InventoryStorage;
import vlsi.parity.InventoryCheckpointScript.InventoryCheckpoint;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** A rejected cold import never publishes partial slot or workspace state. */
public final class InventoryImportContract {
    private static void equal(int[] expected, int[] actual, String label) {
        if (!Arrays.equals(expected, actual)) throw new AssertionError(label);
    }

    private static int[] contents(InventoryStorage storage) {
        var frame = new dev.yog.script.Ref<>(new int[storage.CapacityCount() + 2 * storage.TotalSlots()]);
        storage.WriteCheckpoint(frame, 0);
        return frame.value;
    }

    private static void storageInvariant() {
        var geometry = new BoardGeometry();
        var storage = new InventoryStorage();
        int[] codes = {22 + 2 * 256};
        int[] slots = new int[18];
        slots[0] = 0;
        slots[1] = 17;
        slots[16] = 65535; // Stale ID in an empty slot is legal.
        int[] capacities = {64};
        int[] originalSlots = slots.clone();
        if (!geometry.Replace(4, new int[] {0}) || !storage.Initialize(geometry, codes, capacities, slots))
            throw new AssertionError("initial inventory rejected");
        int[] initial = contents(storage);
        slots[1] = 64;
        capacities[0] = 4;
        equal(initial, contents(storage), "caller aliases");
        if (storage.InitializeElectrical(geometry, codes, capacities, slots))
            throw new AssertionError("overfull electrical storage import");
        equal(initial, contents(storage), "overfull import changed storage");
        // Preserve the native mover's historical overfull-slot semantics.
        if (!storage.Initialize(geometry, codes, capacities, slots) || storage.Quantity(0, 0) != 64)
            throw new AssertionError("native snapshot import changed semantics");
        if (!storage.InitializeElectrical(geometry, codes, new int[] {64}, originalSlots))
            throw new AssertionError("reset original storage");
        equal(initial, contents(storage), "reset original storage differs");
        capacities[0] = 64;
        slots[17] = 1;
        if (storage.Initialize(geometry, codes, capacities, slots))
            throw new AssertionError("occupied unknown item");
        equal(initial, contents(storage), "invalid last slot changed storage");
        slots[17] = 0;
        for (int cap : new int[] {0, 256, -1}) {
            if (storage.Initialize(geometry, codes, new int[] {cap}, slots))
                throw new AssertionError("invalid capacity accepted");
            equal(initial, contents(storage), "invalid dictionary changed storage");
        }
        if (storage.Initialize(geometry, codes, capacities, new int[16]))
            throw new AssertionError("wrong slot count accepted");
        equal(initial, contents(storage), "wrong layout changed storage");
        if (!storage.InitializeElectrical(geometry, codes, capacities, slots))
            throw new AssertionError("exact-capacity/empty stale slot rejected");
        if (storage.Quantity(0, 0) != 64 || storage.Item(0, 8) != 65535 || storage.Quantity(0, 8) != 0)
            throw new AssertionError("valid replacement differs");
    }

    private static void workspacePublication() {
        var workspace = new RedstoneWorkspace();
        int[] indices = {0};
        int[] state = {22 + 2 * 256, 0, 0, 0, 0, 0, 0, 0};
        int[] capacities = {64};
        int[] slots = new int[18];
        slots[1] = 17;
        if (!workspace.InitializeInventory(4, indices, state, capacities, slots, 17L)
            || !workspace.Step()) throw new AssertionError("initial workspace");
        int[] initial = workspace.CheckpointInventory();
        slots[17] = 65;
        if (workspace.InitializeInventory(4, indices, state, capacities, slots, 99L))
            throw new AssertionError("invalid inventory accepted");
        equal(initial, workspace.CheckpointInventory(), "inventory replacement was not atomic");
        int[] invalid = {27, 0, 0, 0, 0, 0, 0, 0};
        if (workspace.Initialize(4, indices, invalid)
            || workspace.InitializeMotion(4, indices, invalid)
            || workspace.InitializeInventory(4, indices, invalid, capacities, new int[0], 0L)
            || workspace.Initialize(4, indices, new int[7]))
            throw new AssertionError("invalid domain or shape accepted");
        equal(initial, workspace.CheckpointInventory(), "failed initialization changed history/board");
        if (!workspace.Initialize(4, indices, new int[] {1, 0, 0, 0, 0, 0, 0, 0})
            || workspace.HasTicked() || workspace.IsQuiet() || workspace.CheckpointInventory().length != 0)
            throw new AssertionError("static mode publication did not reset");
    }

    private static void maximumDictionary() {
        var geometry = new BoardGeometry();
        var storage = new InventoryStorage();
        int[] capacities = new int[65536], slots = new int[18];
        for (int i = 0; i < capacities.length; i++) capacities[i] = 1 + i % 255;
        slots[0] = 65535;
        slots[1] = capacities[65535];
        if (!geometry.Replace(4, new int[] {0})
            || !storage.InitializeElectrical(geometry, new int[] {22 + 2 * 256}, capacities, slots))
            throw new AssertionError("maximum dictionary rejected");
        int[] expected = Arrays.copyOf(capacities, capacities.length + slots.length);
        System.arraycopy(slots, 0, expected, capacities.length, slots.length);
        Arrays.fill(capacities, 0);
        Arrays.fill(slots, 0);
        equal(expected, contents(storage), "maximum dictionary detached copy");
        if (storage.InitializeElectrical(geometry, new int[] {22 + 2 * 256}, capacities, slots))
            throw new AssertionError("invalid dictionary accepted");
        equal(expected, contents(storage), "maximum dictionary changed after rejection");
    }

    private static void checkpointColumns() {
        final var random = new java.util.Random(0xB0A4D);
        final var checkpoint = new InventoryCheckpoint();
        for (int trial = 0; trial <= 4096; trial++) {
            int count = trial == 0 ? 0 : random.nextInt(64);
            int capacities = trial == 0 ? 0 : trial == 4096 ? 65536 : random.nextInt(128);
            int slots = trial == 0 ? 0 : random.nextInt(96);
            int[] frame = new int[9 + count * 9 + capacities + slots * 2];
            for (int i = 0; i < frame.length; i++) frame[i] = random.nextInt();
            frame[0] = 1;
            frame[2] = trial % 2;
            frame[1] = frame[2] == 1 && trial % 3 == 0 ? 1 : 0;
            frame[3] = 1 + random.nextInt(32);
            frame[4] = count;
            frame[5] = capacities;
            frame[6] = slots;
            int[] indices = new int[count], cells = new int[count * 8];
            int[] dictionary = new int[capacities], items = new int[slots * 2];
            for (int i = 0; i < count; i++) {
                indices[i] = frame[9 + i * 9];
                for (int f = 0; f < 8; f++) cells[i * 8 + f] = frame[10 + i * 9 + f];
            }
            int start = 9 + count * 9;
            for (int i = 0; i < capacities; i++) dictionary[i] = frame[start + i];
            for (int i = 0; i < items.length; i++) items[i] = frame[start + capacities + i];
            long rng = ((long) frame[8] << 32) | Integer.toUnsignedLong(frame[7]);
            if (!checkpoint.Read(frame)) throw new AssertionError("valid frame rejected " + trial);
            if (checkpoint.Size != frame[3] || checkpoint.Quiet != (frame[1] != 0)
                || checkpoint.HasTicked != (frame[2] != 0) || checkpoint.RandomState != rng)
                throw new AssertionError("header changed " + trial);
            int[][] published = {checkpoint.Indices, checkpoint.Cells, checkpoint.Capacities, checkpoint.Slots};
            Arrays.fill(frame, 0); // Output must own detached columns.
            if (checkpoint.Read(frame)) throw new AssertionError("malformed frame accepted " + trial);
            if (published[0] != checkpoint.Indices || published[1] != checkpoint.Cells
                || published[2] != checkpoint.Capacities || published[3] != checkpoint.Slots
                || checkpoint.RandomState != rng)
                throw new AssertionError("rejection replaced published state " + trial);
            equal(indices, checkpoint.Indices, "checkpoint indices");
            equal(cells, checkpoint.Cells, "checkpoint cells");
            equal(dictionary, checkpoint.Capacities, "checkpoint dictionary");
            equal(items, checkpoint.Slots, "checkpoint slots");
        }
        System.out.println("Inventory checkpoint: 4097 detached frames and rejection checks PASS");
    }

    public static void main(String[] args) {
        checkpointColumns();
        maximumDictionary();
        storageInvariant();
        workspacePublication();
        System.out.println("Inventory import and workspace publication contract: PASS");
    }
}
