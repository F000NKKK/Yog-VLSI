package vlsi.parity;

import java.util.Arrays;

public final class NestedChildStepParity {
    private static long[] expected(long mask,long budget,long used) {
        if((mask&1)==0) return new long[]{1,0,0,0,budget,0};
        if((mask&2)!=0) return new long[]{1,0,0,0,budget,1};
        if((mask&4)==0) return new long[]{0,0,0,0,budget,12};
        if(budget==0) return new long[]{1,0,1,0,budget,12};
        if(used<0 || used>budget) return new long[]{0,0,0,0,budget,123};
        boolean settled=used<budget;
        return new long[]{1,1,settled?0:1,settled?1:0,budget-used,123};
    }

    private static long check(NestedChildStepPolicyScript.NestedChildStepPolicy policy,long mask,long budget,long used,long digest) {
        long[] events={0};
        var r=policy.Run((mask&1)!=0,budget,
            () -> {events[0]=events[0]*10+1;return (mask&2)!=0;},
            () -> {events[0]=events[0]*10+2;return (mask&4)!=0;},
            offered -> {if(offered!=budget)throw new AssertionError("budget");events[0]=events[0]*10+3;return used;});
        long[] actual={r.Success()?1:0,r.Stepped()?1:0,r.Pending()?1:0,r.Settled()?1:0,r.Left(),events[0]};
        if(!Arrays.equals(actual,expected(mask,budget,used))) throw new AssertionError(Arrays.toString(actual));
        for(long value:actual) digest=(digest^value)*1099511628211L;
        return digest;
    }

    public static void main(String[] args) {
        var policy=new NestedChildStepPolicyScript.NestedChildStepPolicy();
        long digest=0xcbf29ce484222325L;
        int cases=0;
        for(long budget:new long[]{0,1,2,127,255,Integer.MAX_VALUE,0x80000000L,0xffffffffL})
            for(long mask=0;mask<8;mask++)
                for(long used:new long[]{-1,0,1,budget-1,budget,budget+1}) {
                    digest=check(policy,mask,budget,used,digest); cases++;
                }
        long seed=0x7d74ef9a95c32L;
        for(int i=0;i<8192;i++) {
            seed=seed*6364136223846793005L+1;
            long budget=seed>>>32;
            long used=switch(i%6) {
                case 0 -> -1;
                case 1 -> 0;
                case 2 -> budget-1;
                case 3 -> budget;
                case 4 -> budget+1;
                default -> budget/2;
            };
            digest=check(policy,seed&7,budget,used,digest); cases++;
        }
        System.out.println("PASS: "+cases+" child decisions, exact callback order, digest "+Long.toUnsignedString(digest,16));
    }
}
