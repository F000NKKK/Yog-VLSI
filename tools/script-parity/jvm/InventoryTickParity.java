package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.RedstoneWorkspaceScript.RedstoneWorkspace;

/** Full native tick with item movement, electrical decisions, and comparators. */
public final class InventoryTickParity {
    private record Tick(int[] cells, InventoryParity.State inventory) {
        static Tick read(ByteBuffer input, int count) {
            int[] cells = new int[count * 8];
            for (int i = 0; i < cells.length; i++) cells[i] = input.getInt();
            return new Tick(cells, InventoryParity.State.read(input, count));
        }

        long verify(RedstoneWorkspace workspace, int[] indices, String label) {
            int[] actualIndices = workspace.SnapshotIndices();
            InventoryParity.equal(indices.length, actualIndices.length, label + " indices");
            int[] actual = workspace.Snapshot();
            InventoryParity.equal(cells.length, actual.length, label + " state size");
            for (int i = 0; i < actual.length; i++)
                InventoryParity.equal(cells[i], actual[i], label + " cell " + indices[i / 8] + " field " + i % 8);
            InventoryParity.equal(inventory.rng(), workspace.InventoryRandomState(), label + " rng");
            long fields = actual.length + 1;
            for (int i = 0; i < indices.length; i++) {
                InventoryParity.equal(indices[i], actualIndices[i], label + " cell index " + i);
                int[] slots = inventory.slots()[i];
                InventoryParity.equal(slots.length / 2, workspace.InventorySlotCount(i), label + " slot count " + i);
                fields += 2;
                for (int j = 0; j < slots.length / 2; j++) {
                    InventoryParity.equal(slots[j * 2], workspace.InventoryItem(i, j), label + " slot id " + i + "/" + j);
                    InventoryParity.equal(slots[j * 2 + 1], workspace.InventoryQuantity(i, j), label + " slot count " + i + "/" + j);
                    fields += 2;
                }
            }
            return fields;
        }
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        InventoryParity.equal(0x544e4956, input.getInt(), "magic");
        InventoryParity.equal(1, input.getInt(), "version");
        var workspace = new RedstoneWorkspace();
        int cases = 0, ticks = 0;
        long fields = 0;
        while (input.hasRemaining()) {
            int size = input.getInt(), count = input.getInt();
            int[] indices = new int[count];
            for (int i = 0; i < count; i++) indices[i] = input.getInt();
            int[] capacities = new int[input.getInt()];
            for (int i = 0; i < capacities.length; i++) capacities[i] = input.getInt();
            Tick initial = Tick.read(input, count);
            int[] slots = initial.inventory().packedSlots();
            if (!workspace.InitializeInventory(size, indices, initial.cells(), capacities, slots, initial.inventory().rng()))
                throw new AssertionError("inventory initialize rejected " + cases);
            if (workspace.Checkpoint().length != 0 || workspace.CheckpointMotion().length != 0
                || workspace.Advance(new int[0], 1).length != 0 || workspace.AdvanceMotion(new int[0], 1).length != 0
                || workspace.SettleBudget(1).length != 0 || workspace.SettleMotionBudget(1).length != 0)
                throw new AssertionError("incomplete inventory checkpoint exposed");
            int[] invalidSlots = slots.clone();
            invalidSlots[invalidSlots.length - 1] = 256;
            if (workspace.InitializeInventory(size, indices, initial.cells(), capacities, invalidSlots, initial.inventory().rng()))
                throw new AssertionError("overfull electrical inventory accepted " + cases);
            fields += initial.verify(workspace, indices, "initial and rejected replacement " + cases);
            int steps = input.getInt();
            for (int step = 0; step < steps; step++) {
                int changes = input.getInt();
                for (int i = 0; i < changes; i++)
                    if (!workspace.SetPortInput(input.getInt(), input.getInt())) throw new AssertionError("port input");
                if (!workspace.Step()) throw new AssertionError("step rejected " + cases + "/" + step);
                fields += Tick.read(input, count).verify(workspace, indices, "case " + cases + " tick " + step);
                ticks++;
            }
            cases++;
        }
        if (!workspace.Initialize(4, new int[] {0}, new int[] {1, 0, 0, 0, 0, 0, 0, 0})
            || workspace.InventorySlotCount(0) != 0 || workspace.Checkpoint().length != 10)
            throw new AssertionError("inventory state leaked into static reinitialization");
        InventoryParity.equal(64, cases, "cases");
        InventoryParity.equal(2304, ticks, "ticks");
        System.out.printf("Inventory full tick parity: %d boards, %d ticks, %d exact state fields%n", cases, ticks, fields);
    }
}
