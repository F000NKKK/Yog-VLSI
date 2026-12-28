package vlsi.parity;

/** Production JournalBudget, compiled from the actual authored Yog Script. */
public final class JournalBudgetParity {
    private static long saturatedAdd(long current, long count) {
        return Long.compareUnsigned(count, -1L-current)>0 ? -1L : current+count;
    }

    private static void check(boolean condition, String detail) {
        if (!condition) throw new AssertionError(detail);
    }

    public static void main(String[] args) {
        for(long tier : new long[]{0,1,31,32,33,0xffffffffL}) {
            var budget = new JournalBudgetScript.JournalBudget(-1L,tier);
            long words=0,steps=0,limit=-1L,random=0x594f475343617374L;
            for(int i=0;i<65536;i++) {
                random=random*6364136223846793005L+1442695040888963407L;
                if(i%17==0) { budget.Clear(); words=0; steps=0; }
                if(i%7==0) {
                    limit=i%2==0?random:random&0xffffL;
                    budget.ResetLimit(limit);
                }
                check(budget.Due()==(Long.compareUnsigned(words,limit)>=0||steps>=Math.max(tier,32)), "due before "+i);
                int updating=(int)random&Integer.MAX_VALUE;
                long reply=Long.rotateLeft(random,27), stepBudget=random>>>32;
                boolean newTick=(random&1)!=0;
                budget.Record(updating,reply,stepBudget,newTick);
                words=saturatedAdd(saturatedAdd(saturatedAdd(words,updating),reply),newTick?2:1);
                steps=Math.min(0xffffffffL,steps+stepBudget);
                check(budget.Words()==words&&budget.Steps()==steps,"counter "+i);
                check(budget.Due()==(Long.compareUnsigned(words,limit)>=0||steps>=Math.max(tier,32)), "due after "+i);
            }
        }
        System.out.println("PASS: 393216 actual JVM journal records including unsigned saturation and reset");
    }
}
