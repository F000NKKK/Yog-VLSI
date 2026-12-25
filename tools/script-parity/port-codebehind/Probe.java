import dev.yog.api.YogBus;
import vlsi.parity.PortBridgeScript.GeneratedYui56696577732f506f7274.Snapshot;
import vlsi.parity.PortScript.Port;

public final class Probe {
    private static java.lang.reflect.Method bindings;
    private static Snapshot apply(int op,String text) throws Exception {
        return (Snapshot) bindings.invoke(null,op,text);
    }
    private static void require(boolean value,String what) {if(!value)throw new AssertionError(what);}
    public static void main(String[] args) throws Exception {
        bindings=vlsi.parity.PortBridgeScript.GeneratedYui56696577732f506f7274.class.getDeclaredMethod("Bindings",int.class,String.class);
        bindings.setAccessible(true);
        require(!Port.Load("bad",2,0,true,"chip","redstone",4096),"invalid mode accepted");
        require(!apply(6,"").Binding8()&&YogBus.calls==0,"invalid load submitted");
        require(Port.Load("old",0,0,false,"chip","redstone",4096),"chip load");
        require(apply(1,"сигнал").Binding1().equals("сигнал"),"label edit");
        require(apply(3,"").Binding3()&&apply(4,"").Binding5(),"chip mode");
        apply(5,"42");
        require(apply(6,"").Binding8()&&YogBus.calls==1&&YogBus.mode==2&&YogBus.channel.equals("")&&YogBus.label.equals("сигнал"),"rejected chip submit");
        YogBus.accept=true;
        require(!apply(6,"").Binding8()&&YogBus.calls==2,"accepted chip submit");
        require(!apply(6,"").Binding8()&&YogBus.calls==2,"duplicate submit");
        require(Port.Load("red",1,12,true,"chip","redstone",4096),"redstone reopen");
        require(apply(4,"").Binding3()&&!apply(0,"").Binding5(),"redstone bidi blocked");
        require(apply(5,"256").Binding7().equals("256"),"channel edit");
        require(!apply(6,"").Binding8()&&YogBus.calls==3&&YogBus.mode==1&&YogBus.channel.equals("256")&&YogBus.label.equals("red"),"redstone submit");
        System.out.println("PORT CODE-BEHIND PASS (controlled native boundary)");
    }
}
