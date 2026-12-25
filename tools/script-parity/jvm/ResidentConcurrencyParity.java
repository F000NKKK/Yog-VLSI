package vlsi.parity;

import dev.yog.script.Shared;
import dev.yog.script.threading.Lock;
import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.ArrayList;
import java.util.concurrent.*;
import java.util.concurrent.locks.ReentrantLock;
import vlsi.parity.ResidentLeaseScript.ResidentLease;
import vlsi.parity.ResidentSessionsScript.ResidentSessions;

/** Checks the real generated lease boundaries, not a second registry. */
public final class ResidentConcurrencyParity {
    private static final String EPOCH = "generation";
    private static final int[] INDICES = {0, 1, 2};
    private static final int[] STATE = {23,0,0,0,0,0,0,0, 3,0,0,0,0,0,0,0, 279,0,0,0,0,0,0,0};
    private static final int[] EMPTY = {};
    private static final int TIMEOUT_SECONDS = 5;

    private static void require(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    private static void open(ResidentSessions sessions, String owner, String token) {
        require(EPOCH.equals(sessions.Open(owner, token, 4, INDICES, STATE, false)), "open " + owner);
    }

    // Test instrumentation: hold an actual lease while another caller queues.
    // No production method or timing guess is needed to choose the interleaving.
    private static ResidentLease find(ResidentSessions sessions, String owner, String token) throws Exception {
        var method = ResidentSessions.class.getDeclaredMethod("Find", String.class, String.class);
        method.setAccessible(true);
        var shared = (Shared<?>) method.invoke(sessions, owner, token);
        require(shared != null, "missing test lease");
        return (ResidentLease) shared.Value();
    }

    private static Object field(Object owner, String name) throws Exception {
        Field field = owner.getClass().getDeclaredField(name);
        field.setAccessible(true);
        return field.get(owner);
    }

    private static void awaitQueued(ReentrantLock mutex, Thread caller) throws Exception {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(TIMEOUT_SECONDS);
        while (!mutex.hasQueuedThread(caller)) {
            require(caller.isAlive() && System.nanoTime() < deadline, "caller did not queue at its lease");
            Thread.sleep(1);
        }
    }

    private static void independentOwnerAndRetainedHandle() throws Exception {
        var sessions = new ResidentSessions(EPOCH);
        open(sessions, "alpha", "old");
        open(sessions, "beta", "b");
        int[] betaBefore = sessions.Snapshot("beta", "b", EPOCH);
        var retained = find(sessions, "alpha", "old");
        var state = (Lock<?>) field(retained, "_state");
        var mutex = (ReentrantLock) field(state, "lock");
        var blocked = new FutureTask<>(() -> sessions.Advance("alpha", "old", EPOCH, new int[]{0,15}, 1));
        var caller = new Thread(blocked, "blocked-alpha");
        caller.setDaemon(true);
        // The freshly opened beta can finish even with alpha waiting.
        var beta = new FutureTask<>(() -> sessions.Snapshot("beta", "b", EPOCH));
        var other = new Thread(beta, "independent-beta");
        other.setDaemon(true);
        var guard = state.Enter();
        try {
            caller.start();
            awaitQueued(mutex, caller);
            other.start();
            require(Arrays.equals(betaBefore, beta.get(TIMEOUT_SECONDS, TimeUnit.SECONDS)), "beta changed or blocked");
            require(!blocked.isDone(), "alpha escaped its lease lock");
            require(!sessions.Close("alpha", "wrong"), "wrong token closed live lease");
            // Main owns the old lock. Close is reentrant in the actual JVM
            // Lock implementation; the waiting old request cannot proceed.
            require(sessions.Close("alpha", "old"), "close old while caller waits");
            open(sessions, "alpha", "new");
            require(retained.Snapshot().length == 0, "retained closed handle is still live");
            require(sessions.Snapshot("alpha", "old", EPOCH).length == 0, "old token reached new lease");
            require(sessions.Snapshot("alpha", "new", "stale").length == 0, "old epoch reached new lease");
            require(sessions.Snapshot("alpha", "new", EPOCH).length != 0, "new lease blocked on old lease");
        } finally {
            guard.Dispose();
        }
        try {
            require(blocked.get(TIMEOUT_SECONDS, TimeUnit.SECONDS).length == 0, "waiting request revived closed lease");
            int[] newSnapshot = sessions.Snapshot("alpha", "new", EPOCH);
            require(newSnapshot.length == STATE.length + 2, "new snapshot shape");
            require(Arrays.equals(Arrays.copyOfRange(newSnapshot, 2, newSnapshot.length), STATE), "old queued update changed new lease");
            require(Arrays.equals(betaBefore, sessions.Snapshot("beta", "b", EPOCH)), "alpha changed beta");
            require(sessions.Close("alpha", "new") && sessions.Close("beta", "b"), "close remaining owners");
        } finally {
            caller.join(TimeUnit.SECONDS.toMillis(TIMEOUT_SECONDS));
            other.join(TimeUnit.SECONDS.toMillis(TIMEOUT_SECONDS));
        }
    }

    private static void closeDoesNotBlockAnotherOwner() throws Exception {
        var sessions = new ResidentSessions(EPOCH);
        open(sessions, "alpha", "a");
        open(sessions, "beta", "b");
        var retained = find(sessions, "alpha", "a");
        var state = (Lock<?>) field(retained, "_state");
        var mutex = (ReentrantLock) field(state, "lock");
        var close = new FutureTask<>(() -> sessions.Close("alpha", "a"));
        var caller = new Thread(close, "closing-alpha");
        caller.setDaemon(true);
        var beta = new FutureTask<>(() -> sessions.Advance("beta", "b", EPOCH, new int[]{0,15}, 1));
        var other = new Thread(beta, "advancing-beta");
        other.setDaemon(true);
        var guard = state.Enter();
        try {
            caller.start();
            awaitQueued(mutex, caller);
            other.start();
            require(beta.get(TIMEOUT_SECONDS, TimeUnit.SECONDS).length == 4, "closing alpha blocked beta");
            require(!close.isDone(), "close did not wait for its owner");
        } finally {
            guard.Dispose();
        }
        require(close.get(TIMEOUT_SECONDS, TimeUnit.SECONDS), "waiting close lost");
        require(retained.Snapshot().length == 0, "closed retained state");
        require(sessions.Close("beta", "b"), "close beta");
        caller.join(TimeUnit.SECONDS.toMillis(TIMEOUT_SECONDS));
        other.join(TimeUnit.SECONDS.toMillis(TIMEOUT_SECONDS));
    }

    private static void exactlyOneConcurrentOpen() throws Exception {
        var sessions = new ResidentSessions(EPOCH);
        var workers = Executors.newFixedThreadPool(8);
        try {
            for (int round = 0; round < 64; round++) {
                var start = new CountDownLatch(1);
                var results = new ArrayList<Future<String>>();
                for (int i = 0; i < 8; i++) {
                    String token = "open-" + round + "-" + i;
                    results.add(workers.submit(() -> {
                        start.await();
                        return EPOCH.equals(sessions.Open("owner", token, 4, INDICES, STATE, false)) ? token : "";
                    }));
                }
                start.countDown();
                String winner = "";
                for (var result : results) {
                    String token = result.get(TIMEOUT_SECONDS, TimeUnit.SECONDS);
                    if (!token.isEmpty()) {
                        require(winner.isEmpty(), "multiple open winners");
                        winner = token;
                    }
                }
                require(!winner.isEmpty(), "no open winner");
                require(sessions.Snapshot("owner", winner, EPOCH).length != 0, "winner missing");
                require(sessions.Close("owner", winner), "close open winner");
            }
        } finally {
            workers.shutdownNow();
            require(workers.awaitTermination(TIMEOUT_SECONDS, TimeUnit.SECONDS), "open workers did not stop");
        }
    }

    private static void exactlyOneConcurrentClose() throws Exception {
        var sessions = new ResidentSessions(EPOCH);
        var workers = Executors.newFixedThreadPool(8);
        try {
            for (int round = 0; round < 128; round++) {
                String token = "token-" + round;
                open(sessions, "owner", token);
                var start = new CountDownLatch(1);
                var results = new ArrayList<Future<Boolean>>();
                for (int i = 0; i < 8; i++) {
                    results.add(workers.submit(() -> {
                        start.await();
                        return sessions.Close("owner", token);
                    }));
                }
                start.countDown();
                int winners = 0;
                for (var result : results) if (result.get(TIMEOUT_SECONDS, TimeUnit.SECONDS)) winners++;
                require(winners == 1, "close winner count " + winners);
                require(sessions.Snapshot("owner", token, EPOCH).length == 0, "closed entry survived");
            }
        } finally {
            workers.shutdownNow();
            require(workers.awaitTermination(TIMEOUT_SECONDS, TimeUnit.SECONDS), "close workers did not stop");
        }
    }

    public static void main(String[] args) throws Exception {
        independentOwnerAndRetainedHandle();
        closeDoesNotBlockAnotherOwner();
        exactlyOneConcurrentOpen();
        exactlyOneConcurrentClose();
        System.out.println("PASS: independent lease progress, queued stale request, 64 x 8 concurrent open, 128 x 8 concurrent close");
    }
}
