import dev.yog.YogBus;
import vlsi.parity.PortBridgeScript.GeneratedYui6361626c65732f706f72742f76696577732f7363726970742f506f7274.Snapshot;
import vlsi.parity.PortScript.Port;
import vlsi.parity.PortSnapshotScript.PortSnapshot;

public final class Probe {
    private static java.lang.reflect.Method bindings;
    private static int checked;
    private static Snapshot apply(int op,String text) throws Exception {
        return (Snapshot) bindings.invoke(null,op,text);
    }
    private static void require(boolean value,String what) {checked++;if(!value)throw new AssertionError(what);}
    public static void main(String[] args) throws Exception {
        bindings=vlsi.parity.PortBridgeScript.GeneratedYui6361626c65732f706f72742f76696577732f7363726970742f506f7274.class.getDeclaredMethod("Bindings",int.class,String.class);
        bindings.setAccessible(true);
        require(!Port.Load(new PortSnapshot(true,"bad",2,0,true,"redstone",4096)),"invalid mode accepted");
        require(!apply(6,"").Binding8()&&YogBus.calls==0,"invalid load submitted");
        require(Port.Load(new PortSnapshot(true,"old",0,0,false,"chip",4096)),"chip load");
        require(apply(1,"сигнал").Binding1().equals("сигнал"),"label edit");
        require(apply(3,"").Binding3()&&apply(4,"").Binding5(),"chip mode");
        apply(5,"42");
        require(apply(6,"").Binding8()&&YogBus.calls==1&&YogBus.mode==2&&YogBus.channel.equals("")&&YogBus.label.equals("сигнал"),"rejected chip submit");
        YogBus.accept=true;
        require(!apply(6,"").Binding8()&&YogBus.calls==2,"accepted chip submit");
        require(!apply(6,"").Binding8()&&YogBus.calls==2,"duplicate submit");
        require(Port.Load(new PortSnapshot(true,"red",1,12,true,"redstone",4096)),"redstone reopen");
        require(apply(4,"").Binding3()&&!apply(0,"").Binding5(),"redstone bidi blocked");
        require(apply(5,"256").Binding7().equals("256"),"channel edit");
        require(!apply(6,"").Binding8()&&YogBus.calls==3&&YogBus.mode==1&&YogBus.channel.equals("256")&&YogBus.label.equals("red"),"redstone submit");
        apply(8,"");
        require(!apply(0,"").Binding8()&&YogBus.closes==1,"close clears draft");
        require(!apply(6,"").Binding8()&&YogBus.calls==3,"closed submit blocked");
        YogBus.pending=new YogBus.Snapshot(true,"next",2,0,false,"chip",256);
        apply(7,"");
        require(apply(0,"").Binding8()&&apply(0,"").Binding5()&&YogBus.opens==1,"new pending target");
        require(apply(0,"").Binding1().equals("next"),"new label");
        apply(8,"");
        apply(7,"");
        require(!apply(0,"").Binding8()&&apply(0,"").Binding1().isEmpty(),"no pending target");
        require(YogBus.opens==2&&YogBus.closes==2,"lifecycle counts");
        System.out.println("PORT GENERATED VIEW PASS: "+checked+" checks (controlled native transport)");
    }
}
