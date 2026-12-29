package vlsi.parity;

import java.util.ArrayList;
import java.util.List;

/** Independent historical loop, comparing every synchronous host observation. */
public final class SettleLoopParity {
    private static final class Trace {
        private final List<String> events = new ArrayList<>();
        private final boolean perturb;
        private long timer, phase, tick;
        private boolean marked;

        Trace(long timer, long phase, boolean perturb) {
            this.timer=timer;
            this.phase=phase;
            this.perturb=perturb;
        }

        CircuitFingerprintScript.CircuitFingerprint capture() {
            long untimed=Long.MIN_VALUE ^ phase;
            long full=untimed ^ (timer<<32);
            events.add("capture:"+full+":"+untimed);
            return new CircuitFingerprintScript.CircuitFingerprint(full,untimed);
        }

        void step() {
            events.add("step");
            tick++;
            if(timer>0) timer--;
            if(phase>0) phase--;
        }

        void mark() { events.add("mark"); marked=true; }
        boolean idle() { events.add("idle"); return phase==0; }
        long minimum() { events.add("minimum"); return timer; }

        void countDown(long count) {
            events.add("count:"+count);
            timer-=count;
            tick+=count;
            // Deliberately distinguish the post-skip capture from the last
            // actual step, so the oracle detects replacing beforeUntimed.
            if(perturb) phase=1;
        }
    }

    private static long previous(Trace host,long budget,boolean quiet,boolean traced) {
        if(quiet) return 0;
        var before=host.capture();
        long full=before.Full(), untimed=before.Untimed(), n=0;
        while(n<budget) {
            n++;
            host.step();
            var now=host.capture();
            if(now.Full()==full) {
                host.mark();
                return n;
            }
            full=now.Full();
            if(!traced && now.Untimed()==untimed && host.idle()) {
                long count=Math.min(Math.max(0,host.minimum()-1),budget-n);
                if(count>0) {
                    host.countDown(count);
                    n+=count;
                    full=host.capture().Full();
                }
            }
            untimed=now.Untimed();
        }
        return budget;
    }

    public static void main(String[] args) {
        int compared=0;
        for(long budget:new long[]{0,1,2,3,7,31,32,33,127,254,255,256,0xffff_ffffL})
            for(long timer:new long[]{0,1,2,3,10,64,255})
                for(long phase:new long[]{0,1,2,3,7})
                    for(int mode=0;mode<8;mode++) {
                        boolean quiet=(mode&1)!=0, traced=(mode&2)!=0, perturb=(mode&4)!=0;
                        var expected=new Trace(timer,phase,perturb);
                        var actual=new Trace(timer,phase,perturb);
                        var loop=new SimulationSettleLoopScript.SimulationSettleLoop(budget,quiet,traced);
                        long result=loop.Run(actual::capture,actual::step,actual::mark,actual::idle,actual::minimum,actual::countDown);
                        long wanted=previous(expected,budget,quiet,traced);
                        if(result!=wanted || actual.tick!=expected.tick || actual.marked!=expected.marked
                            || actual.timer!=expected.timer || actual.phase!=expected.phase || !actual.events.equals(expected.events))
                            throw new AssertionError("budget="+budget+", timer="+timer+", phase="+phase+", mode="+mode
                                +": "+actual.events+" != "+expected.events);
                        compared++;
                    }
        System.out.println("PASS: "+compared+" settle cases, exact callback ordering and timer-only skips");
    }
}
