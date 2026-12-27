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
    private final File root;
    private final String instanceId;
    private final MutableStateFlow<ClassMappings> mappings;
    private final StateFlow<ClassMappings> classMappings;
    private final StartupDiagnostics.Tracker tracker = new StartupDiagnostics.Tracker();
    private final MutableStateFlow<StartupDiagnostics> diagnostics = StateFlowKt.MutableStateFlow(tracker.snapshot());
    private final StateFlow<StartupDiagnostics> diagnosticFlow = FlowKt.asStateFlow(diagnostics);
    private final EnumMap<Phase, Integer> finishedEntries = new EnumMap<>(Phase.class);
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
        this(options, new StartupHistory(root, id, custom, options), () -> System.nanoTime() / 1_000_000, root, id);
    }

    StartupSession(StartupOptions options, StartupHistory history, LongSupplier time) {
        this(options, history, time, null, null);
    }

    private StartupSession(StartupOptions options, StartupHistory history, LongSupplier time, File root, String id) {
        this.root = root;
        this.instanceId = id;
        this.options = options;
        boolean enabled = options.details && options.mappings != ClassMappings.Mode.OFF;
        mappings = StateFlowKt.MutableStateFlow(ClassMappings.empty(
                enabled ? ClassMappings.Status.PENDING : ClassMappings.Status.DISABLED));
        classMappings = FlowKt.asStateFlow(mappings);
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

    public StateFlow<StartupDiagnostics> getDiagnostics() { return diagnosticFlow; }
    public StateFlow<ClassMappings> getClassMappings() { return classMappings; }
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
        if (root != null && mappings.getValue().status == ClassMappings.Status.PENDING)
            ClassMappings.prepare(root, instanceId, options.mappings).thenAccept(this::loadedMappings);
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

    synchronized void loadedMappings(ClassMappings result) {
        mappings.setValue(result);
        if (stopped || ended || result.size() == 0 && result.status != ClassMappings.Status.RUNTIME) return;
        // A cache miss can finish after the first probes. Relabel the current window
        // without synthesizing task events or resetting the inactivity clock.
        if (task != null) task = named(task);
        int count = recent.size();
        for (int i = 0; i < count; i++) recent.addLast(named(recent.removeFirst()));
        if (count > 0 || task != null) state.setValue(snapshot(now()));
    }

    private StartupTask named(StartupTask value) {
        if (value.kind != StartupTask.Kind.CLASS) return value;
        String fullName = mappings.getValue().lookup(value.id);
        String label = options.classNames.get(value.id);
        if (label == null || label.isEmpty() || label.length() > 200) {
            label = fullName == null ? mappings.getValue().displayName(value.id)
                    : fullName.substring(fullName.lastIndexOf('.') + 1);
            if (label == null) return value;
        }
        return new StartupTask(value.kind, value.id, label, value.startedMs, value.durationUs,
                value.phase, value.index, value.total, fullName);
    }

    private StartupTask observe(StartupTask value) {
        value = named(value);
        if (tracker.record(value)) diagnostics.setValue(tracker.snapshot());
        observations.tryEmit(value);
        return value;
    }

    private void remember(StartupTask value) {
        task = value;
        if (options.recentLimit == 0) return;
        if (recent.size() == options.recentLimit) recent.removeFirst();
        recent.addLast(value);
    }

    private void clearActive() {
        if (!tracker.active.isEmpty()) {
            tracker.active.clear();
            diagnostics.setValue(tracker.snapshot());
        }
    }

    private void parallel(StartupTask item, long now) {
        if (tracker.loader != null && !tracker.loader.equals(item.loader)) return;
        if (item.isActive()) {
            if (tracker.active.size() >= 128 || tracker.active.containsKey(item.token)) return;
        } else {
            recent.remove(tracker.active.get(item.token));
            finishedEntries.merge(item.phase, 1, Integer::sum);
        }
        boolean force = false;
        if (item.phase.ordinal() >= current.phase.ordinal()) {
            force = update(new StartupProgress(item.phase, finishedEntries.getOrDefault(item.phase, 0), 0), now);
        }
        remember(observe(item));
        if (!tracker.active.isEmpty()) task = tracker.active.values().iterator().next();
        lastActivity = now;
        publish(now, force || item.errorClass != null, true);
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
            if (payload != null && tracker.signal(payload)) {
                diagnostics.setValue(tracker.snapshot());
                return;
            }
            if (payload != null && payload.startsWith("END ")) {
                Matcher end = StartupTask.END.matcher(payload);
                if (end.matches()) {
                    StartupTask active = tracker.active.get(Integer.parseInt(end.group(1)));
                    if (active != null) parallel(active.completed(Long.parseLong(end.group(2)), end.group(3)), now);
                }
                return;
            }
            Matcher done = payload == null ? null : StartupTask.DONE.matcher(payload);
            if (done != null && done.matches() && task != null && task.token == 0 && task.isActive()
                    && task.phase == StartupTask.phase(done.group(1)) && task.index == Integer.parseInt(done.group(2))) {
                if (recent.peekLast() == task) recent.removeLast();
                remember(observe(task.completed(Long.parseLong(done.group(3)), null)));
                update(new StartupProgress(task.phase, task.index, task.total), now);
                changed = true;
            } else {
                StartupTask item = StartupTask.parse(payload, line, current.phase, now);
                if (item != null && item.token > 0) {
                    parallel(item, now);
                    return;
                }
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
        if (current.phase.ordinal() >= Phase.READY.ordinal()) clearActive();
        else if (changed && !tracker.active.isEmpty() && (task == null || !task.isActive()))
            task = tracker.active.values().iterator().next();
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
        clearActive();
        long now = now();
        update(new StartupProgress(failed ? Phase.FAILED : Phase.STOPPED), now);
        publish(now, true, true);
        stopWorker();
    }
}
