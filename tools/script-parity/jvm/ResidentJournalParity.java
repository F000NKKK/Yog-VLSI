package vlsi.parity;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public final class ResidentJournalParity {
    private static void require(boolean valid, String context) {
        if (!valid) throw new AssertionError(context);
    }

    private static Object storage(ResidentJournalScript.ResidentJournal journal) {
        try {
            var field = journal.getClass().getDeclaredField("_entries");
            field.setAccessible(true);
            return field.get(journal);
        } catch (ReflectiveOperationException error) {
            throw new AssertionError(error);
        }
    }

    private static void ordered() {
        var journal = new ResidentJournalScript.ResidentJournal(-1L, 0xffff_ffffL);
        var retained = storage(journal);
        long random = 0x594f475343617374L;
        for (int group = 0; group < 1024; group++) {
            var events = new ArrayList<String>();
            var replies = new ArrayList<int[]>();
            boolean matched = true;
            long words = 0, steps = 0;
            for (int frame = 0; frame < 7; frame++) {
                random = random * 6364136223846793005L + 1442695040888963407L;
                long budget = random >>> 32;
                boolean tick = (random & 1) != 0;
                int[] updates = Arrays.copyOf(new int[]{(int)random,255,-1,16,3,0,99}, (group+frame)%8);
                int[] reply = switch((group+frame)%4) {
                    case 0 -> new int[0];
                    case 1 -> new int[]{(int)budget};
                    default -> new int[]{(int)budget,1,-1,15};
                };
                int[] expected = reply.clone();
                if ((group+frame)%13==0) {
                    expected=Arrays.copyOf(expected,expected.length+1);
                    expected[expected.length-1]=99;
                    matched=false;
                }
                words += updates.length + expected.length + 1 + (tick ? 1 : 0);
                steps = Math.min(steps+budget,0xffff_ffffL);
                if(tick) events.add("begin");
                for(int at=0;at<updates.length-1;at+=2) events.add(updates[at]+":"+updates[at+1]);
                events.add("settle:"+budget);
                replies.add(reply);
                journal.Record(updates,budget,tick,expected);
            }
            require(journal.Count()==7 && journal.Words()==words && journal.Steps()==steps,"budget");
            var seen = new ArrayList<String>();
            var iterator=replies.iterator();
            var replay=journal.Replay(() -> seen.add("begin"),
                (id,level) -> seen.add(id+":"+level),
                budget -> {seen.add("settle:"+budget);return iterator.next();});
            require(seen.equals(events) && !iterator.hasNext(),"event order");
            int[] last=replies.getLast();
            require(replay.Matched()==matched && replay.HasLastSteps()==(last.length>0)
                && replay.LastSteps()==(last.length==0?0:last[0]),"report");
            require(journal.Count()==0 && journal.Words()==0 && journal.Steps()==0,"clear");
            require(storage(journal)==retained,"retained list identity");
        }
    }

    private static void fault() {
        var journal = new ResidentJournalScript.ResidentJournal(8,1);
        journal.Record(new int[]{4,9},7,true,new int[]{7,0});
        journal.Record(new int[]{6,12},8,false,new int[]{8,0});
        journal.Record(new int[]{8,15},9,true,new int[]{9,0});
        var prior=storage(journal);
        long words=journal.Words(), steps=journal.Steps();
        var applied=new ArrayList<Long>();
        try {
            journal.Replay(()->{},(id,level)->{},budget->{
                applied.add(budget);
                if(budget==8) throw new IllegalStateException("native fault");
                return new int[]{budget.intValue(),0};
            });
            throw new AssertionError("fault not propagated");
        } catch(IllegalStateException expected) {}
        require(applied.equals(List.of(7L,8L)),"fault order");
        require(storage(journal)!=prior,"fault leaves detached list");
        require(journal.Count()==0 && journal.Words()==words && journal.Steps()==steps && journal.Due(),"fault state");
        journal.ResetLimit(-1L);
        require(!journal.Due(),"reset limit");
        var empty=journal.Replay(()->{throw new AssertionError("empty begin");},
            (id,level)->{throw new AssertionError("empty input");},
            budget->{throw new AssertionError("empty settle");});
        require(empty.Matched() && !empty.HasLastSteps() && journal.Words()==0 && journal.Steps()==0,"empty replay");
        journal.Record(new int[0],0xffff_ffffL,false,new int[]{Integer.MIN_VALUE});
        var reused=journal.Replay(()->{},(id,level)->{},budget->new int[]{Integer.MIN_VALUE});
        require(reused.Matched() && reused.LastSteps()==Integer.MIN_VALUE,"reuse");
    }

    private static void reentrant() {
        var journal = new ResidentJournalScript.ResidentJournal(-1L, 0xffff_ffffL);
        journal.Record(new int[0],1,false,new int[]{1});
        var old = storage(journal);
        journal.Replay(()->{},(id,level)->{},budget->{
            journal.Record(new int[0],2,false,new int[]{2});
            return new int[]{1};
        });
        require(journal.Count()==1 && storage(journal)!=old,"preserve reentrant entry");
        var next = journal.Replay(()->{},(id,level)->{},budget->new int[]{budget.intValue()});
        require(next.Matched() && next.LastSteps()==2,"reentrant replay");
    }

    public static void main(String[] args) {
        ordered();
        fault();
        reentrant();
        System.out.println("PASS: 7168 confirmed frames, ordered callbacks, last steps, mismatch, panic, reset, retained list identity, reentrant reuse");
    }
}
