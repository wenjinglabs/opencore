package io.opencore.core;

import java.io.File;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.LongSupplier;
import java.util.regex.Matcher;
import kotlinx.coroutines.channels.BufferOverflow;
import kotlinx.coroutines.flow.*;
import static io.opencore.core.StartupProgress.Phase;

/** One launch. A conflated display stream and a separate bounded stream of observed changes. */
public final class StartupSession {
    public final StartupOptions options;
    private final StartupHistory history;
    private final LongSupplier time;
    private final long start;
    private final ScheduledExecutorService worker;
    private final MutableStateFlow<StartupProgress> state = StateFlowKt.MutableStateFlow(new StartupProgress(Phase.CHECKING));
    private final MutableSharedFlow<StartupProgress> changes =
            SharedFlowKt.MutableSharedFlow(0, 512, BufferOverflow.DROP_OLDEST);
    private final MutableSharedFlow<StartupTask> observations =
            SharedFlowKt.MutableSharedFlow(0, 512, BufferOverflow.DROP_OLDEST);
    private final SharedFlow<StartupTask> tasks = FlowKt.asSharedFlow(observations);
    private final StateFlow<StartupProgress> progress = FlowKt.asStateFlow(state);
    private final SharedFlow<StartupProgress> events = FlowKt.asSharedFlow(changes);
    private final EnumMap<Phase, Long> times = new EnumMap<>(Phase.class);
    private final ArrayDeque<StartupTask> recent = new ArrayDeque<>();
    private StartupProgress current = state.getValue();
    private StartupTask task;
    private long phaseStart, lastActivity, lastUi, lastDisk = -1000;
    private int stallMs, refreshMs;
    private boolean ended, stopped, loaded;
    private ScheduledFuture<?> ticker;

    StartupSession(File root, String id, File custom, StartupOptions options) {
        this(options, new StartupHistory(root, id, custom, options), () -> System.nanoTime() / 1_000_000);
    }

    StartupSession(StartupOptions options, StartupHistory history, LongSupplier time) {
        this.options = options;
        this.history = history;
        this.time = time;
        this.start = time.getAsLong();
        refreshMs = options.refreshMs;
        stallMs = options.stallMs;
        worker = Executors.newSingleThreadScheduledExecutor(r -> {
            Thread t = new Thread(r, "OpenCore-startup");
            t.setDaemon(true);
            return t;
        });
    }

    public StateFlow<StartupProgress> getProgress() { return progress; }
    public SharedFlow<StartupProgress> getEvents() { return events; }
    /** Includes concurrent samples even when another task owns the visible stage. */
    public SharedFlow<StartupTask> getTasks() { return tasks; }

    /** Includes changes observed since the most recent UI refresh. */
    public synchronized StartupProgress snapshot() { return ended ? state.getValue() : snapshot(now()); }

    public synchronized int getStallMs() { return stallMs; }
    public synchronized int getRefreshMs() { return refreshMs; }

    public synchronized void setStallMs(int value) {
        if (value != 0 && (value < 100 || value > 600000)) throw new IllegalArgumentException("stallMs");
        stallMs = value;
    }

    public synchronized void setRefreshMs(int value) {
        if (value < 40 || value > 5000) throw new IllegalArgumentException("refreshMs");
        refreshMs = value;
        if (ticker != null && !stopped) schedule();
    }

    private void schedule() {
        if (ticker != null) ticker.cancel(false);
        ticker = worker.scheduleWithFixedDelay(this::tick, refreshMs, refreshMs, TimeUnit.MILLISECONDS);
    }

    synchronized void start() {
        if (ticker != null || ended) return;
        worker.execute(() -> {
            history.load();
            synchronized (this) { loaded = true; }
        });
        schedule();
    }

    private long now() { return Math.max(0, time.getAsLong() - start); }

    private StartupProgress snapshot(long now) {
        long age = now - phaseStart;
        long idle = now - lastActivity;
        boolean monitor = current.phase != Phase.READY && current.phase.ordinal() < Phase.PLAYING.ordinal();
        boolean slow = monitor && stallMs > 0 && idle >= stallMs;
        long remaining = loaded && !slow ? history.remaining(current.phase, age) : -1;
        EnumMap<Phase, Long> durations = new EnumMap<>(times);
        durations.merge(current.phase, age, Long::sum);
        return new StartupProgress(current.phase, current.completed, current.total, now, age, idle, remaining,
                loaded ? history.samples() : 0, slow, task, new ArrayList<>(recent), durations);
    }

    /** No file access occurs on the game log callback thread. */
    private void publish(long now, boolean force, boolean event) {
        StartupProgress value = snapshot(now);
        boolean alert = state.getValue().stalled != value.stalled;
        if (event || alert) changes.tryEmit(value);
        if (force || alert || now - lastUi >= refreshMs) {
            state.setValue(value);
            lastUi = now;
        }
        if (ticker != null && !stopped && (force || alert || now - lastDisk >= 250)
                && (options.checkpoints || options.estimates && value.phase == Phase.READY)) {
            lastDisk = now;
            worker.execute(() -> {
                history.checkpoint(value);
                if (value.phase == Phase.READY && force) history.learn(value);
            });
        }
    }

    synchronized void tick() {
        if (!stopped && !ended && current.phase != Phase.READY) publish(now(), false, false);
    }

    private boolean update(StartupProgress next, long now) {
        boolean phaseChange = current.phase != next.phase;
        if (phaseChange) {
            times.merge(current.phase, now - phaseStart, Long::sum);
            phaseStart = now;
            if (next.phase.ordinal() < Phase.STOPPED.ordinal()) task = null;
        }
        current = next;
        lastActivity = now;
        return phaseChange;
    }

    synchronized void phase(Phase phase) {
        if (ended || stopped) return;
        long now = now();
        update(new StartupProgress(phase), now);
        publish(now, true, true);
    }

    private StartupTask observe(StartupTask value) {
        if (value.kind == StartupTask.Kind.CLASS) {
            String alias = options.classNames.get(value.id);
            if (alias != null && !alias.isEmpty() && alias.length() <= 200)
                value = new StartupTask(value.kind, value.id, alias, value.startedMs, value.durationUs,
                        value.phase, value.index, value.total);
        }
        observations.tryEmit(value);
        return value;
    }

    private void remember(StartupTask value) {
        task = value;
        if (options.recentLimit == 0) return;
        if (recent.size() == options.recentLimit) recent.removeFirst();
        recent.addLast(value);
    }

    synchronized void accept(String line) {
        if (ended || stopped || line.length() > 4096) return;
        long now = now();
        StartupProgress next = current.next(line);
        boolean changed = next != current;
        boolean force = changed && update(next, now);
        if (options.details && current.phase.ordinal() < Phase.READY.ordinal()) {
            int marker = line.indexOf("[oc-item] ");
            String payload = marker < 0 ? null : line.substring(marker + 10);
            Matcher done = payload == null ? null : StartupTask.DONE.matcher(payload);
            if (done != null && done.matches() && task != null && task.isActive()
                    && task.phase == StartupTask.phase(done.group(1)) && task.index == Integer.parseInt(done.group(2))) {
                if (recent.peekLast() == task) recent.removeLast();
                remember(observe(new StartupTask(task.kind, task.id, task.displayName, task.startedMs,
                        Long.parseLong(done.group(3)), task.phase, task.index, task.total)));
                update(new StartupProgress(task.phase, task.index, task.total), now);
                changed = true;
            } else {
                StartupTask item = StartupTask.parse(payload, line, current.phase, now);
                if (item != null) item = observe(item);
                if (item != null && item.phase.ordinal() >= current.phase.ordinal()
                        && (item.isActive() || task == null || !task.isActive())) {
                    if (item.kind == StartupTask.Kind.MOD || item.kind == StartupTask.Kind.CLASS) {
                        int count = Math.max(current.phase == item.phase ? current.completed : 0, item.index - 1);
                        if (item.total > 0 && count >= item.total) return;
                        force |= update(new StartupProgress(item.phase, count, item.total), now);
                    }
                    remember(item);
                    lastActivity = now;
                    changed = true;
                }
            }
        }
        if (changed) publish(now, force, true);
        if (current.phase == Phase.PLAYING) stopWorker();
    }

    private void stopWorker() {
        stopped = true;
        if (ticker != null) ticker.cancel(false);
        worker.shutdown();
    }

    synchronized void finish(boolean failed) {
        if (ended) return;
        ended = true;
        long now = now();
        update(new StartupProgress(failed ? Phase.FAILED : Phase.STOPPED), now);
        publish(now, true, true);
        stopWorker();
    }
}
