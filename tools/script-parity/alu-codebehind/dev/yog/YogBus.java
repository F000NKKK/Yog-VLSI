package dev.yog;
import dev.yog.data.YogFrame;
import java.util.ArrayList;
import java.util.List;
import java.util.HashMap;
import java.util.Map;

/** Controlled transport; the generated code uses the real SDK's wire codec. */
public final class YogBus {
    public static final int OK=0, BAD_PAYLOAD=2;
    public interface Handler { int handle(YogMessage in, Out out); }
    public static final class Out {
        private final YogFrame.Packer frame=YogFrame.Packer.take();
        public YogFrame.Packer frame(){ return frame; }
    }
    private static final Map<Integer,Handler> providers=new HashMap<>();
    public static boolean provide(int address,Handler handler){
        return providers.putIfAbsent(address,handler)==null;
    }
    public static YogMessage dispatch(String address,byte[] payload){
        var handler=providers.get(resolve(address));
        if(handler==null) throw new AssertionError("Missing provider: "+address);
        var out=new Out();
        try {
            int status=handler.handle(YogMessage.of(OK,payload),out);
            return YogMessage.of(status,status==OK ? out.frame.finish() : new byte[0]);
        } finally { out.frame.release(); }
    }
    private static final List<String> addresses=new ArrayList<>();
    public static int opens,closes,clears;
    public static int resolve(String address) {
        if(!addresses.contains(address)) addresses.add(address);
        return addresses.indexOf(address);
    }
    public static YogMessage call(int address,YogFrame.Packer request) {
        byte[] bytes=request.finish();
        var input=YogMessage.of(OK,bytes).frame();
        request.release();
        var output=YogFrame.Packer.take();
        int outer=input.begin();
        switch(addresses.get(address)) {
            case "yog-vlsi:script_alu_begin" -> {
                opens++;
                output.putStr("Слоты 1–{max}");
            }
            case "yog-vlsi:script_alu_end" -> {
                closes++;
                output.putBool(true);
            }
            case "yog-vlsi:script_alu_clear" -> {
                clears++;
                output.putBool(true);
            }
            default -> throw new AssertionError(addresses.get(address));
        }
        input.leave(outer);
        input.finish();
        try { return YogMessage.of(OK,output.finish()); }
        finally { output.release(); }
    }
}
