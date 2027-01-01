package dev.yog;

import dev.yog.data.YogFrame;
import java.util.ArrayList;
import java.util.List;

/** Controlled transport only. The real SDK still packs every generated request. */
public final class YogBus {
    public static final int OK = 0;
    private static final List<String> addresses = new ArrayList<>();
    public static long generation;
    public static int opens, closes, calls;
    public static boolean accept = true;
    public record Command(long generation, long session, int action, String name, int tier, int template) {}
    public static Command last;

    public static int resolve(String address) {
        if (!addresses.contains(address)) addresses.add(address);
        return addresses.indexOf(address);
    }

    public static YogMessage call(int address, YogFrame.Packer request) {
        var input = YogMessage.of(OK, request.finish()).frame();
        request.release();
        var output = YogFrame.Packer.take();
        String name = addresses.get(address);
        int outer = input.begin();
        switch (name) {
            case "yog-vlsi:workbench_begin" -> {
                generation = input.getI();
                opens++;
                output.putBool(true);
            }
            case "yog-vlsi:workbench_end" -> {
                closes++;
                output.putBool(true);
            }
            case "yog-vlsi:workbench_send" -> {
                int nested = input.begin();
                last = new Command(input.getI(), input.getI(), (int)input.getI(), input.getStr(),
                    (int)input.getI(), (int)input.getI());
                input.leave(nested);
                calls++;
                output.putBool(accept);
            }
            default -> {
                String key = input.getStr();
                String text = switch (key) {
                    case "yog-vlsi.screen.workbench.tier" -> "Tier: %1$s";
                    case "yog-vlsi.screen.workbench.template" -> "Start: %1$s";
                    case "yog-vlsi.screen.workbench.template_empty" -> "Empty";
                    case "yog-vlsi.screen.workbench.design_tier" -> "%1$s · %2$s ports · %3$s blocks";
                    case "yog-vlsi.screen.workbench.cost_row" -> "%1$s: %2$s (%3$s)";
                    case "yog-vlsi.screen.workbench.free" -> "Free";
                    case "yog-vlsi.screen.workbench.resource_tooltip" -> "%1$s: %2$s\nTakes: %3$s";
                    default -> throw new AssertionError(name + " / " + key);
                };
                output.putBool(true);
                output.putStr(text);
            }
        }
        input.leave(outer);
        input.finish();
        try {
            return YogMessage.of(OK, output.finish());
        } finally {
            output.release();
        }
    }
}
