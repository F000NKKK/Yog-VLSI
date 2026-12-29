package vlsi.parity;

import java.util.ArrayList;
import java.util.List;

public final class ResidentScheduleParity {
    private static void require(boolean valid, String context) {
        if (!valid) throw new AssertionError(context);
    }

    private static final class Trace {
        final List<String> events = new ArrayList<>();
        boolean pending;
        final int shortAt;
        final int expireAt;
        int advances;
        int deadlines;

        Trace(boolean pending, int shortAt, int expireAt) {
            this.pending = pending;
            this.shortAt = shortAt;
            this.expireAt = expireAt;
        }

        int advance(int chunk) {
            events.add("advance:"+chunk);
            pending=false;
            if(chunk==0) return 0;
            return ++advances==shortAt ? chunk-1 : chunk;
        }

        boolean pending() {
            events.add("pending:"+pending);
            return pending;
        }

        boolean expired() {
            boolean result=++deadlines==expireAt;
            events.add("expired:"+result);
            return result;
        }
    }

    private static long reference(Trace trace, long budget, boolean transientFrame, boolean finalFrame) {
        if(transientFrame) trace.advance(0);
        if(budget==0) {
            if(finalFrame || trace.pending()) trace.advance(0);
            return 0;
        }
        return referenceNative(trace,budget);
    }

    private static long referenceNative(Trace trace,long budget) {
        long done=0;
        while(done<budget) {
            int chunk=(int)Math.min(budget-done,32);
            int steps=trace.advance(chunk);
            done+=steps;
            if(steps<chunk || trace.expired()) break;
        }
        return done;
    }

    private static void compare(long budget, boolean transientFrame, boolean finalFrame,
                                boolean pending, int shortAt, int expireAt) {
        if(budget>128 && expireAt==0) expireAt=4;
        var expected=new Trace(pending, shortAt, expireAt);
        var actual=new Trace(pending, shortAt, expireAt);
        var schedule=new ResidentStepScheduleScript.ResidentStepSchedule(budget, transientFrame, finalFrame);
        long result=schedule.Run(actual::advance,actual::pending,actual::expired);
        require(result==reference(expected,budget,transientFrame,finalFrame),"steps");
        require(actual.events.equals(expected.events),"callback order: "+actual.events+" != "+expected.events);
        require(actual.pending==expected.pending,"pending");
    }

    private static void schedule() {
        for(long budget:new long[]{0,1,2,31,32,33,63,64,65,127,128,0xffff_ffffL})
            for(int mask=0;mask<8;mask++)
                for(int shortAt=0;shortAt<5;shortAt++)
                    for(int expireAt=0;expireAt<5;expireAt++)
                        compare(budget,(mask&1)!=0,(mask&2)!=0,(mask&4)!=0,shortAt,expireAt);
    }

    private static void shared() {
        for(long budget:new long[]{0,1,2,31,32,33,63,64,65,127,128,0xffff_ffffL})
            for(int shortAt=0;shortAt<5;shortAt++)
                for(int expireAt=0;expireAt<5;expireAt++) {
                    int deadline=budget>128 && expireAt==0?4:expireAt;
                    var expected=new Trace(false,shortAt,deadline);
                    var actual=new Trace(false,shortAt,deadline);
                    var schedule=new SimulationStepScheduleScript.SimulationStepSchedule(budget);
                    require(schedule.Run(actual::advance,actual::expired)==referenceNative(expected,budget),"shared steps");
                    require(actual.events.equals(expected.events),"shared order");
                }
    }

    private static void ticks() {
        for(boolean nested:new boolean[]{false,true}) {
            var tick=new ResidentTickStateScript.ResidentTickState(nested);
            boolean expected=false;
            require(tick.Nested()==nested,"mode");
            long random=0x594f475343617374L;
            for(int i=0;i<65536;i++) {
                random=random*6364136223846793005L+1442695040888963407L;
                switch((int)((random>>>32)%4)) {
                    case 0,1 -> {tick.Request();if(nested) expected=true;}
                    case 2 -> {require(tick.Take()==expected,"consume");expected=false;}
                    default -> require(tick.Pending()==expected,"pending");
                }
                require(tick.Pending()==expected,"pending after step");
            }
        }
    }

    public static void main(String[] args) {
        schedule();
        shared();
        ticks();
        System.out.println("PASS: 2400 resident schedules, 300 shared schedules, 131072 tick operations, exact callback and deadline ordering");
    }
}
