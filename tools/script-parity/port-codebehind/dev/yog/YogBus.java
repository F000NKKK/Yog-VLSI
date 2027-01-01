package dev.yog;

import dev.yog.data.YogFrame;
import java.util.ArrayList;
import java.util.List;

/** Controlled transport; authored JVM code uses the real SDK's wire codec. */
public final class YogBus {
    public static final int OK = 0;
    private static final List<String> addresses = new ArrayList<>();
    public static int opens, closes, calls, mode;
    public static String label, channel;
    public static boolean accept = false;
    public record Snapshot(boolean present, String label, int mode, int channel,
                           boolean redstone, String title, int limit) {}
    public static Snapshot pending;
    public static int resolve(String address) {
        if (!addresses.contains(address)) addresses.add(address);
        return addresses.indexOf(address);
    }
    public static YogMessage call(int address, YogFrame.Packer request) {
        byte[] bytes=request.finish();
        var input=YogMessage.of(OK,bytes).frame();
        request.release();
        var output=YogFrame.Packer.take();
        String name=addresses.get(address);
        int outer=input.begin();
        switch (name) {
            case "yog-vlsi:script_port_begin" -> {
                opens++;
                var snapshot=pending==null ? new Snapshot(false,"",0,0,false,"",256) : pending;
                pending=null;
                int record=output.begin();
                output.putBool(snapshot.present());
                output.putStr(snapshot.label());
                output.putI(snapshot.mode());
                output.putI(snapshot.channel());
                output.putBool(snapshot.redstone());
                output.putStr(snapshot.title());
                output.putI(snapshot.limit());
                output.end(record);
            }
            case "yog-vlsi:script_port_end" -> {
                closes++;
                output.putBool(true);
            }
            case "yog-vlsi:script_port_commit" -> {
                label=input.getStr();
                mode=(int)input.getI();
                channel=input.getStr();
                calls++;
                if (calls==1 && !java.util.HexFormat.of().formatHex(bytes).equals("030004010cd181d0b8d0b3d0bdd0b0d0bb000e")) throw new AssertionError("commit wire mismatch");
                output.putBool(accept);
            }
            default -> throw new AssertionError(name);
        }
        input.leave(outer);
        input.finish();
        try {
            byte[] result=output.finish();
            if (name.equals("yog-vlsi:script_port_begin") && opens==1)
                if (!java.util.HexFormat.of().formatHex(result).equals("080100040000018004046e65787404636869700a")) throw new AssertionError("snapshot wire mismatch");
            return YogMessage.of(OK, result);
        }
        finally { output.release(); }
    }
}
