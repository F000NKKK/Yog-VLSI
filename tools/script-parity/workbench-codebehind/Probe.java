import dev.yog.YogBus;
import dev.yog.api.YogExportRecord;
import dev.yog.data.YogFrame;
import vlsi.parity.WorkbenchCommandScript.WorkbenchCommand;
import java.util.HexFormat;
import vlsi.parity.WorkbenchScript.Workbench;
import vlsi.parity.WorkbenchSnapshotScript.WorkbenchSnapshot;
import vlsi.parity.WorkbenchMaterialStateScript.WorkbenchMaterialState;
import vlsi.parity.GeneratedYui776f726b62656e63682f76696577732f7363726970742f576f726b62656e6368YuiGScript.GeneratedYui776f726b62656e63682f76696577732f7363726970742f576f726b62656e6368;
import vlsi.parity.GeneratedYui776f726b62656e63682f76696577732f7363726970742f576f726b62656e6368YuiGScript.GeneratedYui776f726b62656e63682f76696577732f7363726970742f576f726b62656e6368.Snapshot;

public final class Probe {
    private static java.lang.reflect.Method bindings;
    private static int checked;
    private static Snapshot apply(int op, String value) throws Exception {
        return (Snapshot) bindings.invoke(null, op, value);
    }
    private static Snapshot apply(int op) throws Exception { return apply(op, ""); }
    private static void require(boolean value, String what) {
        checked++;
        if (!value) throw new AssertionError(what);
    }
    private static WorkbenchSnapshot snapshot(long generation,long session,int kind,long iron,boolean chipFree) {
        var materials = new WorkbenchMaterialState[6];
        String[] names = {"Redstone", "Iron", "Gold", "Quartz", "Wood", "Stone"};
        for (int i=0;i<6;i++) materials[i]=new WorkbenchMaterialState(names[i],"input",
            i==0 ? -1L : i==1 ? iron : 0L, kind==2&&i==1 ? 9L : 0L, i==1 ? 9L : 1L);
        return new WorkbenchSnapshot(generation,session,kind,"Adder","Wood",2,4,chipFree,materials,
            new String[]{"Wood","Stone"},new String[]{"AND","OR"});
    }
    // Exact frames independently decoded and re-encoded by the Rust Schema test.
    private static void frame(String type, Object value, String expected) throws Exception {
        var field = Workbench.class.getDeclaredField(type + "$Wire");
        field.setAccessible(true);
        var packer = YogFrame.Packer.take();
        try {
            ((YogExportRecord) field.get(null)).pack(packer, value);
            require(HexFormat.of().formatHex(packer.finish()).equals(expected), type + " wire parity");
        } finally {
            packer.release();
        }
    }

    public static void main(String[] args) throws Exception {
        frame("BeginRequest", new Workbench.BeginRequest(1), "010200");
        frame("SendRequest", new Workbench.SendRequest(new WorkbenchCommand(1,-1L,0,"Adder",1,1)),
            "070602010000020205416464657206");
        frame("LoadRequest", new Workbench.LoadRequest(new WorkbenchSnapshot(1,-1L,2,"Adder","Wood",2,4,true,
            new WorkbenchMaterialState[]{new WorkbenchMaterialState("Iron","input",-1L,9,9)},
            new String[]{"Wood","Stone"},new String[]{"AND","OR"})),
            "191802010400010408010106050203011212020201040202050605416464657204576f6f640449726f6e05696e7075740553746f6e6503414e44024f5223");
        bindings=GeneratedYui776f726b62656e63682f76696577732f7363726970742f576f726b62656e6368.class
            .getDeclaredMethod("Bindings",int.class,String.class);
        bindings.setAccessible(true);
        var closed=apply(0);
        require(closed.Binding18() && !closed.Binding25() && !closed.Binding30(),"closed initial");
        require(!Workbench.Load(snapshot(1,1,1,0,true)),"closed snapshot blocked");
        apply(7);
        require(YogBus.opens==1&&YogBus.generation==1,"actual open hook");
        require(Workbench.Load(snapshot(1,Long.MAX_VALUE,1,0,true)),"blank");
        var blank=apply(0);
        require(blank.Binding21()&&!blank.Binding25()&&blank.Binding2().equals("18446744t"),"blank bindings and u64");
        require(blank.Binding0().contains("18446744073709551615"),"unsigned tooltip");
        require(!Workbench.Load(snapshot(1,2,1,0,true)),"wrong session rejected");
        require(apply(1,"  Adder  ").Binding25(),"name edit");
        require(apply(2).Binding23().equals("Tier: Stone"),"tier selection");
        require(apply(3).Binding24().equals("Start: AND"),"template selection");
        require(Workbench.Load(snapshot(1,Long.MAX_VALUE,1,0,true)),"same session refresh");
        require(apply(0).Binding22().equals("  Adder  "),"draft retained");
        YogBus.accept=false;
        require(apply(4).Binding22().equals("  Adder  "),"rejected command keeps name");
        require(YogBus.last.equals(new YogBus.Command(1,Long.MAX_VALUE,0,"Adder",1,1)),"actual command frame");
        YogBus.accept=true;
        require(apply(4).Binding22().equals(""),"accepted command clears name");
        require(Workbench.Load(snapshot(1,Long.MAX_VALUE,2,8,true)),"written, insufficient iron");
        var shortage=apply(0);
        require(shortage.Binding20()&&!shortage.Binding30()&&shortage.Binding28().size()==1,"cost and disabled fabricate");
        require(shortage.Binding28().get(0).Binding0().equals("Iron: 1 (0.8)"),"cost label");
        require(shortage.Binding28().get(0).Binding1()==0xffb02020L,"shortage color");
        int calls=YogBus.calls;
        apply(6);
        require(YogBus.calls==calls,"insufficient material command rejected");
        require(Workbench.Load(snapshot(1,Long.MAX_VALUE,2,9,false))&&!apply(0).Binding30(),"occupied output");
        require(Workbench.Load(snapshot(1,Long.MAX_VALUE,2,9,true))&&apply(0).Binding30(),"affordable");
        apply(5); require(YogBus.last.action()==1,"edit frame");
        apply(6); require(YogBus.last.action()==2,"fabricate frame");
        apply(8);
        require(YogBus.closes==1&&!apply(0).Binding30(),"actual close hook");
        require(!Workbench.Load(snapshot(1,Long.MAX_VALUE,2,9,true)),"late closed snapshot");
        apply(7); require(YogBus.generation==2,"reopened generation");
        require(!Workbench.Load(snapshot(1,Long.MAX_VALUE,1,0,true)),"old generation");
        require(Workbench.Load(snapshot(2,1,1,0,true)),"new lower session");
        require(apply(0).Binding22().isEmpty()&&apply(0).Binding23().equals("Tier: Wood"),"reopened clean draft");
        System.out.println("WORKBENCH GENERATED VIEW PASS: "+checked+" checks (controlled native transport)");
    }
}
