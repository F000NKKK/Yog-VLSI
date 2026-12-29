package vlsi.parity;

import java.util.Arrays;
import java.util.TreeMap;

public final class ResidentOutputsParity {
    private static void require(boolean valid, String context) {
        if (!valid) throw new AssertionError(context);
    }

    private static boolean valid(TreeMap<Long, Integer> previous, long budget, int[] reply) {
        if (reply.length < 2 || (reply.length - 2) % 2 != 0
            || (reply.length - 2) / 2 != previous.size()) return false;
        int steps = reply[0], quiet = reply[1], limit = (int) budget;
        if (steps < 0 || steps > limit || (quiet != 1 && (quiet != 0 || steps != limit))) return false;
        int i = 2;
        for (long key : previous.keySet()) {
            if (reply[i] != (int) key || reply[i+1] < 0 || reply[i+1] > 15) return false;
            i += 2;
        }
        return true;
    }

    private static ResidentOutputsScript.ResidentOutputs create(TreeMap<Long, Integer> previous, long[] indices) {
        int[] rows = new int[indices.length * 2];
        for (int i=0;i<indices.length;i++) {
            previous.put(indices[i], i%16);
            rows[i*2]=(int)indices[i];
            rows[i*2+1]=i%16;
        }
        return new ResidentOutputsScript.ResidentOutputs(rows,15);
    }

    private static void check(ResidentOutputsScript.ResidentOutputs outputs, TreeMap<Long,Integer> previous,
                              long budget, int[] reply) {
        boolean expected=valid(previous,budget,reply);
        int[] original=reply.clone();
        require(outputs.TryApply(budget,reply)==expected,"validation "+budget+" "+Arrays.toString(reply));
        require(Arrays.equals(original,reply),"reply mutated");
        if(expected) for(int i=2;i<reply.length;i+=2) previous.put(Integer.toUnsignedLong(reply[i]),reply[i+1]);
        for(var port:previous.entrySet()) require(outputs.Get(port.getKey())==port.getValue(),"level "+port.getKey());
        for(long id:new long[]{0,1,2,0x7fff_fffeL,0x7fff_ffffL,0x8000_0000L,0x8000_0001L,0xffff_ffffL})
            require(outputs.Get(id)==previous.getOrDefault(id,0),"missing "+id);
    }

    private static void ordered() {
        long[] indices={0,7,0x7fff_ffffL,0x8000_0000L,0x8000_0010L,0xffff_ffffL};
        var previous=new TreeMap<Long,Integer>();
        var outputs=create(previous,indices);
        long random=0x594f475343617374L;
        for(int frame=0;frame<8192;frame++) {
            random=random*6364136223846793005L+1442695040888963407L;
            long budget=switch(frame%16) {
                case 0 -> 0xffff_ffffL;
                case 1 -> 0x8000_0000L;
                case 2 -> Integer.MAX_VALUE;
                default -> (random&0xffff_ffffL)%33;
            };
            int[] reply=new int[2+2*indices.length];
            reply[0]=(int)budget;
            reply[1]=frame%2;
            for(int i=0;i<indices.length;i++) {
                reply[2+i*2]=(int)indices[i];
                reply[3+i*2]=(int)((random >>> (i*4))&15);
            }
            switch(frame%11) {
                case 0 -> {}
                case 1 -> reply=Arrays.copyOf(reply,reply.length-1);
                case 2 -> reply=Arrays.copyOf(reply,reply.length+1);
                case 3 -> reply[0]=-1;
                case 4 -> reply[1]=2;
                case 5 -> reply[2]^=1;
                case 6 -> reply[reply.length-1]=16;
                case 7 -> reply[reply.length-1]=-1;
                case 8 -> reply[4]=reply[2];
                case 9 -> {int t=reply[2];reply[2]=reply[4];reply[4]=t;}
                default -> {reply[0]=0;reply[1]=1;}
            }
            check(outputs,previous,budget,reply);
        }
    }

    private static void boundaries() {
        for(long[] indices:new long[][]{new long[0],new long[]{0xffff_ffffL}}) {
            var previous=new TreeMap<Long,Integer>();
            var outputs=create(previous,indices);
            for(long budget:new long[]{0,1,32,Integer.MAX_VALUE,0x8000_0000L,0xffff_ffffL})
                for(int steps:new int[]{-1,0,1,31,32,Integer.MAX_VALUE})
                    for(int quiet:new int[]{-1,0,1,2}) {
                        int[] reply=indices.length==0?new int[]{steps,quiet}:new int[]{steps,quiet,-1,15};
                        check(outputs,previous,budget,reply);
                        check(outputs,previous,budget,Arrays.copyOf(reply,1));
                    }
        }
    }

    public static void main(String[] args) {
        ordered();
        boundaries();
        System.out.println("PASS: 8768 resident reply cases, unsigned ids, signed budget, exact ordering and transactional output");
    }
}
