package dev.yog;
import dev.yog.data.YogFrame;
import java.util.ArrayList;
import java.util.List;

/** Controlled transport; the generated code uses the real SDK's wire codec. */
public final class YogBus {
    public static final int OK=0;
    private static final List<String> addresses=new ArrayList<>();
    public static int opens,closes,calls,size,channel;
    public static boolean accept;
    public record Snapshot(boolean present,int size,int channel,int maxSize,int channels,int busChannels,String summaryFormat) {}
    public static Snapshot pending;
    public static int resolve(String address) {
        if(!addresses.contains(address)) addresses.add(address);
        return addresses.indexOf(address);
    }
    public static YogMessage call(int address,YogFrame.Packer request) {
        byte[] bytes=request.finish();
        var input=YogMessage.of(OK,bytes).frame();
        request.release();
        var output=YogFrame.Packer.take();
        String name=addresses.get(address);
        int outer=input.begin();
        switch(name) {
            case "yog-vlsi:script_display_begin" -> {
                opens++;
                var s=pending==null?new Snapshot(false,0,0,1024,18,256,""):pending;
                pending=null;
                int record=output.begin();
                output.putBool(s.present());
                output.putI(s.size());
                output.putI(s.channel());
                output.putI(s.maxSize());
                output.putI(s.channels());
                output.putI(s.busChannels());
                output.putStr(s.summaryFormat());
                output.end(record);
            }
            case "yog-vlsi:script_display_end" -> {
                closes++;
                output.putBool(true);
            }
            case "yog-vlsi:script_display_commit" -> {
                size=(int)input.getI();
                channel=(int)input.getI();
                calls++;
                output.putBool(accept);
                if(calls==1 && !java.util.HexFormat.of().formatHex(bytes).equals("048010de0300"))
                    throw new AssertionError("commit wire mismatch");
            }
            default -> throw new AssertionError(name);
        }
        input.leave(outer);
        input.finish();
        try {
            byte[] result=output.finish();
            if(name.equals("yog-vlsi:script_display_begin") && opens==1
                    && !java.util.HexFormat.of().formatHex(result).equals("0a0110de038010248004002bd09ad0b0d0bdd0b0d0bbd18b207b66697273747de280937b6c6173747d3a20d0b4d0b0d0bdd0bdd18bd0b52c"))
                throw new AssertionError("snapshot wire mismatch");
            return YogMessage.of(OK,result);
        } finally {output.release();}
    }
}
