import dev.yog.api.YogBus;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.Arrays;

public final class Probe {
    record Quote(int[] depths, double[] costs, double printShare, int maxDepth) {}
    static volatile double checksum;
    static Quote[] quotes(int n) {
        Quote[] q = new Quote[32];
        for (int p = 0; p < 32; p++) {
            int[] d = new int[n]; double[] c = new double[n*6];
            for (int r = 0; r < n; r++) d[r] = r == 0 ? 1 : 1 + (r+p)%4;
            for (int i = 0; i < c.length; i++) c[i]=((i*97+p*53+7)%10001)/7.0;
            q[p]=new Quote(d,c,0.5,4);
        }
        return q;
    }
    static void directJvm() throws Throwable {
        Class<?> type = Class.forName("yogscript.yog_vlsi.FabricationQuoteScript$FabricationQuote");
        MethodHandle method=MethodHandles.privateLookupIn(type,MethodHandles.lookup()).findStatic(type,"Calculate",MethodType.methodType(double[].class,int[].class,double[].class,double.class,int.class));
        for (int n : new int[]{1,16,128}) {
            Quote[] inputs=quotes(n); int rounds=n==1?16384:n==16?8192:2048; double[] times=new double[21]; double expectedChecksum=0;
            for(int i=0;i<24;i++) {
                long start=System.nanoTime();double sum=0;
                for(int r=0;r<rounds;r++) { Quote q=inputs[r&31];double[] out=(double[])method.invokeExact(q.depths(),q.costs(),q.printShare(),q.maxDepth()); for(double x:out)sum+=x; }
                long elapsed=System.nanoTime()-start; checksum=sum;
                if(i==0) expectedChecksum=sum; else if(expectedChecksum!=sum) throw new AssertionError("checksum");
                if(i>=3) times[i-3]=(double)elapsed/rounds;
            }
            Arrays.sort(times);System.out.printf(java.util.Locale.ROOT,"VLSI-JVM-DIRECT rows=%d ns=%.1f block_p95_ns=%.1f checksum=%s%n",n,times[10],times[19],expectedChecksum);
        }
    }
    public static void main(String[] args) throws Throwable {
        System.load(args[0]); dev.yog.NativeBridge.nativeInit(args[1]);
        if(args[2].equals("baseline")) Class.forName("yogscript.yog_vlsi.FabricationQuoteScript$$Load").getDeclaredConstructor().newInstance();
        Boolean passed=YogBus.call("vlsi-fabrication-parity:run_local_quote_probe",0,Boolean.class);
        if(!Boolean.TRUE.equals(passed)) throw new AssertionError("quote parity probe failed: "+passed);
        if(args[2].equals("baseline")) directJvm();
        System.out.println("PASS: actual VLSI "+args[2]+" Rust caller to provider");
    }
}
