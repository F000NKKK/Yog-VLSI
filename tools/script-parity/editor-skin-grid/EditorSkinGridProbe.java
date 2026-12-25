import vlsi.parity.EditorSkinGridScript.EditorGridFace;
import vlsi.parity.EditorSkinGridScript.EditorRegion;
import vlsi.parity.EditorSkinGridScript.EditorRoom;
import vlsi.parity.EditorSkinGridScript.EditorSkinGrid;

/** JVM oracle for each ordered grid line and intersection of the native-selected model. */
public final class EditorSkinGridProbe {
    private static int[] low(EditorRegion r) { return new int[]{r.MinX(),r.MinY(),r.MinZ()}; }
    private static int[] high(EditorRegion r) { return new int[]{r.MaxX(),r.MaxY(),r.MaxZ()}; }

    private static EditorRegion slice(EditorRegion r, int axis, int coordinate) {
        int[] lo = low(r), hi = high(r);
        lo[axis] = hi[axis] = coordinate;
        return new EditorRegion(lo[0],lo[1],lo[2],hi[0],hi[1],hi[2]);
    }

    private static java.util.List<Integer> grid(int min, int max, int origin) {
        var result = new java.util.ArrayList<Integer>();
        for (int v=min;v<=max;v++) if (Math.floorMod(v-origin,8)==0) result.add(v);
        return result;
    }

    private static void same(EditorRegion expected, EditorRegion actual) {
        if (!expected.equals(actual)) throw new AssertionError(expected+" != "+actual);
    }

    private static long check(EditorRegion face, EditorRegion interior, EditorGridFace plan) {
        int[] lo = low(face), hi = high(face), origin = low(interior);
        int[] span = java.util.stream.IntStream.range(0,3).filter(a->lo[a]!=hi[a]).toArray();
        int a=span[0], b=span[1];
        var first=grid(lo[a],hi[a],origin[a]);
        var second=grid(lo[b],hi[b],origin[b]);
        same(face,plan.Face());
        if(plan.First().Axis()!=a||plan.Second().Axis()!=b||
            plan.First().Count()!=first.size()||plan.Second().Count()!=second.size())
            throw new AssertionError("incorrect grid axes or counts");
        for(int i=0;i<first.size();i++)same(slice(face,a,first.get(i)),plan.FirstLine(i));
        for(int j=0;j<second.size();j++)same(slice(face,b,second.get(j)),plan.SecondLine(j));
        for(int i=0;i<first.size();i++)for(int j=0;j<second.size();j++)
            same(slice(slice(face,a,first.get(i)),b,second.get(j)),plan.Crossing(i,j));
        return 1L+first.size()+second.size()+(long)first.size()*second.size();
    }

    public static void main(String[] args) {
        long writes=0;
        int[][] origins={{-29999680,-17},{-13,7},{0,0},{320,-1},{29999680,31}};
        for(int size=1;size<=256;size++)for(int[] origin:origins){
            var room=new EditorRoom(origin[0],10,origin[1],size);
            var interior=room.Bounds(0);
            var grid=new EditorSkinGrid(interior);
            var skin=room.Bounds(2);
            for(int axis:new int[]{1,0,2})for(boolean upper:new boolean[]{false,true}){
                var face=skin.Face(axis,upper);
                writes+=check(face,interior,grid.ForFace(face));
            }
        }
        var interior=new EditorRegion(0,0,0,15,15,15);
        var grid=new EditorSkinGrid(interior);
        for(var face:new EditorRegion[]{new EditorRegion(1,0,1,3,0,3),new EditorRegion(0,0,1,0,9,3),new EditorRegion(-7,-7,0,-1,-1,0)})
            writes+=check(face,interior,grid.ForFace(face));
        System.out.println("EDITOR SKIN JVM PASS: "+writes+" ordered writes");
    }
}
