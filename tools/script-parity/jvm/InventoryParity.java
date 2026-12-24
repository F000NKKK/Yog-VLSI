package vlsi.parity;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.InventoryFixtureScript.InventoryFixture;
import vlsi.parity.InventoryStorageScript.InventoryStorage;
import vlsi.parity.BoardGeometryScript.BoardGeometry;

/** Compare the exact ordered slot, timer and random state after each native mover phase. */
public final class InventoryParity {
    static void equal(long expected, long actual, String label) {
        if (expected != actual) throw new AssertionError(label + ": " + expected + " != " + actual);
    }

    record State(long rng, int[] timers, int[] fill, int[][] slots) {
        static State read(ByteBuffer input, int count) {
            long rng = input.getLong();
            int[] timers = new int[count], fill = new int[count];
            int[][] slots = new int[count][];
            for (int i = 0; i < count; i++) {
                timers[i] = input.getInt();
                fill[i] = input.getInt();
                slots[i] = new int[input.getInt() * 2];
                for (int j = 0; j < slots[i].length; j++) slots[i][j] = input.getInt();
            }
            return new State(rng, timers, fill, slots);
        }

        int[] packedSlots() {
            int length = 0;
            for (int[] slot : slots) length += slot.length;
            int[] result = new int[length];
            int at = 0;
            for (int[] slot : slots) {
                System.arraycopy(slot, 0, result, at, slot.length);
                at += slot.length;
            }
            return result;
        }

        long verify(InventoryFixture fixture, String label) {
            equal(rng, fixture.RandomState(), label + " rng");
            long fields = 1;
            for (int i = 0; i < slots.length; i++) {
                equal(timers[i], fixture.Timer(i), label + " timer " + i);
                equal(fill[i], fixture.Fill(i), label + " comparator fill " + i);
                equal(slots[i].length / 2, fixture.SlotCount(i), label + " slot count " + i);
                fields += 3;
                for (int j = 0; j < slots[i].length / 2; j++) {
                    equal(slots[i][j * 2], fixture.Item(i, j), label + " item " + i + "/" + j);
                    equal(slots[i][j * 2 + 1], fixture.Quantity(i, j), label + " quantity " + i + "/" + j);
                    fields += 2;
                }
            }
            return fields;
        }
    }

    private static void setTimers(InventoryFixture fixture, int[] timers) {
        for (int i = 0; i < timers.length; i++) fixture.SetTimer(i, timers[i]);
    }

    private static void rebind() {
        var geometry = new BoardGeometry();
        var storage = new InventoryStorage();
        int dropper = 22 + 2 * 256;
        int[] slots = new int[18];
        slots[1] = 17;
        if (!geometry.Replace(4, new int[] {0, 3})
            || !storage.Initialize(geometry, new int[] {1, dropper}, new int[] {64}, slots))
            throw new AssertionError("initial layout");
        if (!geometry.Replace(4, new int[] {1, 2, 3})
            || !storage.Rebind(geometry, new int[] {1, 1, dropper + 4096}))
            throw new AssertionError("valid shifted/triggered inventory rejected");
        equal(9, storage.Count(2), "shifted slots");
        equal(17, storage.Quantity(2, 0), "shifted quantity");
        if (!geometry.Replace(4, new int[] {1, 2, 4})
            || storage.Rebind(geometry, new int[] {1, 1, dropper}))
            throw new AssertionError("moved inventory accepted");
        equal(17, storage.Quantity(2, 0), "failed layout preserved previous projection");
    }

    public static void main(String[] args) throws Exception {
        ByteBuffer input = ByteBuffer.wrap(Files.readAllBytes(Path.of(args[0]))).order(ByteOrder.LITTLE_ENDIAN);
        equal(0x564e4956, input.getInt(), "magic");
        equal(1, input.getInt(), "version");
        rebind();
        var fixture = new InventoryFixture();
        int cases = 0, phases = 0;
        long fields = 0;
        while (input.hasRemaining()) {
            int size = input.getInt(), count = input.getInt();
            int[] indices = new int[count], codes = new int[count];
            for (int i = 0; i < count; i++) { indices[i] = input.getInt(); codes[i] = input.getInt(); }
            int[] capacities = new int[input.getInt()];
            for (int i = 0; i < capacities.length; i++) capacities[i] = input.getInt();
            State before = State.read(input, count);
            int[] packed = before.packedSlots();
            if (!fixture.Initialize(size, indices, codes, capacities, packed, before.rng()))
                throw new AssertionError("invalid native inventory " + cases);
            setTimers(fixture, before.timers());
            // Import must detach from caller-owned arrays and reject malformed
            // late slot values without discarding the previous instance.
            int saved = packed[packed.length - 1];
            packed[packed.length - 1] = -1;
            if (fixture.Initialize(size, indices, codes, capacities, packed, before.rng()))
                throw new AssertionError("bad late slot accepted");
            fields += before.verify(fixture, "before " + cases);
            packed[packed.length - 1] = saved;
            int steps = input.getInt();
            for (int step = 0; step < steps; step++) {
                int[] timers = new int[count], received = new int[count];
                for (int i = 0; i < count; i++) { timers[i] = input.getInt(); received[i] = input.getInt(); }
                setTimers(fixture, timers);
                if (!fixture.Advance(received)) throw new AssertionError("advance rejected");
                State after = State.read(input, count);
                fields += after.verify(fixture, "case " + cases + " step " + step);
                phases++;
            }
            cases++;
        }
        equal(128, cases, "cases");
        equal(3072, phases, "phases");
        System.out.printf("Inventory parity: %d boards, %d sequential mover phases, %d exact fields%n", cases, phases, fields);
    }
}
