package vlsi.parity;

import java.util.ArrayList;
import java.util.List;

public final class TableAnalysisParity {
    private record Scenario(int width, int target, int every, int failAt, int slowAt) {}
    private record Event(boolean forecast, long first, long second) {}
    private record Outcome(int reason, int known) {}

    private static final class Probe {
        private final Scenario scenario;
        private final List<Event> trace = new ArrayList<>();
        private int known = 1;
        private int attempted;
        private int rows;

        Probe(Scenario scenario) { this.scenario = scenario; }

        TableAnalysisStepScript.TableAnalysisStep transition(int state, int mask) {
            trace.add(new Event(false, state, mask));
            attempted++;
            if (attempted == scenario.failAt()) {
                return new TableAnalysisStepScript.TableAnalysisStep(false, known);
            }
            if (known < scenario.target() && attempted % scenario.every() == 0) known++;
            return new TableAnalysisStepScript.TableAnalysisStep(true, known);
        }

        boolean forecast(long total, long done) {
            trace.add(new Event(true, total, done));
            return ++rows != scenario.slowAt();
        }
    }

    private static Outcome previous(Probe probe) {
        int width = probe.scenario.width();
        int state = 0;
        long done = 0;
        while (state < probe.known) {
            for (int mask = 0; mask < width; mask++) {
                if (!probe.transition(state, mask).Settled()) return new Outcome(1, probe.known);
                done++;
            }
            state++;
            long total = (long) probe.known * width;
            if (total > 4096) return new Outcome(2, probe.known);
            if (!probe.forecast(total, done)) return new Outcome(3, probe.known);
        }
        return new Outcome(0, probe.known);
    }

    public static void main(String[] args) {
        var policy = new TableAnalysisScript.TableAnalysis();
        int cases = 0;
        long events = 0;
        for (int bits = 0; bits <= 12; bits++) {
            int width = 1 << bits;
            int capacity = 4096 / width;
            for (int target : new int[]{1, 2, capacity, capacity + 1, capacity + width}) {
                for (int every : new int[]{1, 2, width + 1}) {
                    for (int[] failure : new int[][]{
                            {0, 0}, {1, 0}, {width, 0}, {width + 1, 0},
                            {0, 1}, {0, 2}, {0, capacity}, {width + 1, 1}}) {
                        var scenario = new Scenario(width, target, every, failure[0], failure[1]);
                        var oracle = new Probe(scenario);
                        var expected = previous(oracle);
                        var actual = new Probe(scenario);
                        var result = policy.Explore(width, actual::transition, actual::forecast);
                        if (!expected.equals(new Outcome(result.Reason(), result.KnownStates()))
                                || !actual.trace.equals(oracle.trace)) throw new AssertionError(scenario);
                        cases++;
                        events += actual.trace.size();
                    }
                }
            }
        }
        System.out.println("PASS: " + cases + " exploration scenarios; " + events
                + " exact transition/forecast callbacks");
    }
}
