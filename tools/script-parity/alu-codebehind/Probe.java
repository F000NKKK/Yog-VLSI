import dev.yog.YogBus;
import java.util.HexFormat;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.AluScript.Alu;
import vlsi.parity.AluSnapshotScript.AluSnapshot;
import vlsi.parity.AluBridgeScript.GeneratedYui616c752f76696577732f7363726970742f416c75.Snapshot;

public final class Probe {
    private static java.lang.reflect.Method bindings;
    private static int checked;
    private static Snapshot apply(int op) throws Exception {
        return (Snapshot) bindings.invoke(null, op, "");
    }
    private static void require(boolean value,String what) {
        checked++;
        if(!value) throw new AssertionError(what);
    }
    private static AluSnapshot frame(int working,int max,boolean wires){
        return new AluSnapshot("Алмаз",working,max,wires,
            "АЛУ {tier}: {chips}/{max}", "Слоты 1–{max}");
    }
    public static void main(String[] args) throws Exception {
        bindings=vlsi.parity.AluBridgeScript.GeneratedYui616c752f76696577732f7363726970742f416c75.class
            .getDeclaredMethod("Bindings",int.class,String.class);
        bindings.setAccessible(true);
        require(!Alu.Apply(frame(1,4,true)),"closed view accepted");
        require(!apply(1).Binding1() && YogBus.clears==0,"closed clear");
        require(apply(2).Binding2().equals("Слоты 1–0"),"initial slots");
        require(YogBus.opens==1,"one opening");
        require(!apply(0).Binding1() && apply(0).Binding0().isEmpty(),"empty opening");
        // Exercise the real generated Provide handler and exact Rust Schema bytes.
        new vlsi.parity.AluScript.$Load();
        var wire=Files.readAllLines(Path.of(args[0]));
        var bad=YogBus.dispatch("yog-vlsi:script_alu_apply",HexFormat.of().parseHex(wire.get(0)));
        require(bad.status()==YogBus.BAD_PAYLOAD,"flat snapshot must be rejected");
        var reply=YogBus.dispatch("yog-vlsi:script_alu_apply",HexFormat.of().parseHex(wire.get(1)));
        require(reply.ok(),"native request decoded");
        var response=reply.frame();
        require(response.getBool(),"provider accepted native request");
        response.finish();
        require(apply(0).Binding0().equals("АЛУ Алмаз: 1/4") && apply(0).Binding1(),"decoded native frame updates bindings");
        for(var invalid:new AluSnapshot[]{frame(1,0,true),frame(-1,4,true),frame(5,4,true),frame(1,9,true)})
            require(!Alu.Apply(invalid),"invalid projection accepted");
        for(int max=1; max<=8; max++){
            for(int working=0; working<=max; working++){
                require(Alu.Apply(frame(working,max,true)),"valid projection");
                var current=apply(0);
                require(current.Binding0().equals("АЛУ Алмаз: "+working+"/"+max),"title");
                require(current.Binding2().equals("Слоты 1–"+max) && current.Binding1(),"slots and clear binding");
            }
        }
        apply(1);
        require(YogBus.clears==1,"clear call");
        require(Alu.Apply(frame(1,4,false)),"next frame");
        require(!apply(0).Binding1(),"clear disabled after ack");
        apply(1);
        require(YogBus.clears==1,"disabled clear sent");
        apply(3);
        require(YogBus.closes==1 && apply(0).Binding0().isEmpty(),"close");
        require(!Alu.Apply(frame(1,4,true)),"late closed frame");
        apply(2);
        require(YogBus.opens==2 && !apply(0).Binding1() && apply(0).Binding0().isEmpty(),"reopen");
        require(Alu.Apply(frame(0,1,false)),"new board");
        require(apply(0).Binding0().equals("АЛУ Алмаз: 0/1"),"new board title");
        apply(3);
        require(YogBus.closes==2,"two close events");
        System.out.println("ALU CODE-BEHIND PASS: "+checked+" checks (controlled native boundary)");
    }
}
