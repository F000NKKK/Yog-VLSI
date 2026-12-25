import dev.yog.api.YogBus;
import vlsi.parity.DisplayBridgeScript.GeneratedYui56696577732f446973706c6179.Snapshot;
import vlsi.parity.DisplayScript.Display;

public final class Probe {
    private static java.lang.reflect.Method bindings;
    private static Snapshot apply(int op, String text) throws Exception {
        return (Snapshot) bindings.invoke(null, op, text);
    }
    private static void require(boolean value, String what) {
        if (!value) throw new AssertionError(what);
    }
    private static void request(int calls, int size, int channel) {
        require(YogBus.calls == calls && YogBus.size == size && YogBus.channel == channel,
                "unexpected native request: " + YogBus.calls + ", " + YogBus.size + ", " + YogBus.channel);
    }
    public static void main(String[] args) throws Exception {
        bindings = vlsi.parity.DisplayBridgeScript.GeneratedYui56696577732f446973706c6179.class
            .getDeclaredMethod("Bindings", int.class, String.class);
        bindings.setAccessible(true);
        var format = "Каналы {first}–{last}: данные";
        require(!Display.Load(0, 1, 1024, 18, 256, format), "invalid load");
        for (int op : new int[]{3, 4, 5}) require(!apply(op, "100").Binding3(), "invalid action");
        require(YogBus.calls == 0, "invalid load contacted boundary");
        require(Display.Load(8, 1, 1024, 18, 256, format), "load");
        require(apply(1, "65535").Binding0().equals("65535"), "size edit");
        for (String text : new String[]{"", "x", "0", "-0", "65536", "１２"}) {
            var edited = apply(2,text);
            require(edited.Binding1().equals(text) && edited.Binding2().equals("Каналы 1–18: данные"), "invalid channel summary");
        }
        require(apply(2,"+25").Binding2().equals("Каналы 25–42: данные"), "plus channel");
        require(apply(2,"65535").Binding2().equals("Каналы 239–256: данные"), "clamped summary");
        require(apply(3,"").Binding3(), "rejected click closed edit");
        request(1,1024,239);
        // Same generated frame, actual Enter payload, independent of the last
        // TextChanged event. Existing operations 1/2/3 are unchanged.
        require(apply(4,"bad").Binding3(), "rejected size submit");
        request(2,8,239);
        require(apply(5," 17 ").Binding2().equals("Каналы 17–34: данные"), "submit payload summary");
        request(3,8,17);
        YogBus.accept=true;
        require(!apply(4,"+64").Binding3(), "accepted Enter did not finish edit");
        request(4,64,17);
        require(!apply(3,"").Binding3() && !apply(5,"3").Binding3(), "duplicate accepted");
        require(apply(0,"").Binding1().equals(" 17 "), "closed submit changed model");
        request(4,64,17);
        require(Display.Load(1024,239,1024,18,256,format), "reopen");
        require(!apply(5,"240").Binding3(), "channel Enter");
        request(5,1024,239);
        require(Display.Load(8,1,1024,18,256,format), "second reopen");
        require(!apply(3,"").Binding3(), "Done click");
        request(6,8,1);
        System.out.println("DISPLAY CODE-BEHIND PASS (controlled native boundary)");
    }
}
