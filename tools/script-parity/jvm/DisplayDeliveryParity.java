package vlsi.parity;

import dev.yog.bus.YogTypes.BlockPos;
import dev.yog.bus.YogTypes.Point;
import java.util.ArrayList;
import java.util.List;

public final class DisplayDeliveryParity {
    public static void main(String[] args) {
        long[] ticks={0,1,19,20,21,40,-16,-1}, times={0,1,19,20,-2,-1};
        int cases=0;
        for(long tick:ticks) {
            var service=new DisplayDeliveryServiceScript.DisplayDeliveryService(tick);
            for(int size:new int[]{1,8,1024}) {
                double reach=160.0+size;
                for(double[] delta:new double[][]{{0,0,0},{reach,0,0},{reach+1,0,0},{0,-reach,0},{0,0,reach},{reach,reach,0},{Double.NaN,0,0},{0,Double.POSITIVE_INFINITY,0}}) {
                    int x=-300,y=64,z=190;
                    double px=x+delta[0],py=y+size/2.0+delta[1],pz=z+delta[2];
                    double dx=px-x,dy=py-(y+size/2.0),dz=pz-z;
                    for(String dimension:List.of("overworld","nether")) for(boolean same:new boolean[]{false,true}) for(long shown:times) {
                        boolean visible=dimension.equals("overworld") && !(dx*dx+dy*dy+dz*dz>reach*reach);
                        boolean publish=visible && (!same || Long.remainderUnsigned(tick,20)==0);
                        var expected=new ArrayList<String>();
                        if(visible) {
                            expected.add("read");
                            if(publish) expected.add(Long.toUnsignedString(Long.compareUnsigned(tick,shown)>=0?tick-shown:0));
                        }
                        var trace=new ArrayList<String>();
                        boolean actual=service.Deliver("overworld",dimension,new BlockPos(x,y,z),size,new Point(px,py,pz),shown,
                            ()->{trace.add("read");return same;},
                            age->trace.add(Long.toUnsignedString(age)));
                        if(actual!=publish || !trace.equals(expected)) throw new AssertionError("case "+cases+": "+trace+" != "+expected);
                        cases++;
                    }
                }
            }
        }
        if(cases!=4608)throw new AssertionError(cases);
        System.out.println("DisplayDelivery parity: "+cases+" ordered decisions");
    }
}
