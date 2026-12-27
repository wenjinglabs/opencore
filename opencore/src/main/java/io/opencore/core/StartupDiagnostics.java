package io.opencore.core;

import java.util.*;

/** Observed coverage, not a prediction based on loader version. Never retains arbitrary game logs. */
public final class StartupDiagnostics {
    public final String agentLoader;
    public final Set<StartupTask.Kind> observed, unavailable;
    public final List<StartupTask> activeMods, slowestMods, failedMods;
    public final int completedCount, failedCount;

    private StartupDiagnostics(Tracker t) {
        agentLoader = t.loader;
        observed = Collections.unmodifiableSet(t.observed.clone());
        unavailable = Collections.unmodifiableSet(t.unavailable.clone());
        activeMods = Collections.unmodifiableList(new ArrayList<>(t.active.values()));
        slowestMods = Collections.unmodifiableList(new ArrayList<>(t.slowest));
        failedMods = Collections.unmodifiableList(new ArrayList<>(t.failed));
        completedCount = t.completed;
        failedCount = t.errors;
    }

    static final class Tracker {
        String loader;
        final EnumSet<StartupTask.Kind> observed = EnumSet.noneOf(StartupTask.Kind.class);
        final EnumSet<StartupTask.Kind> unavailable = EnumSet.noneOf(StartupTask.Kind.class);
        final LinkedHashMap<Integer, StartupTask> active = new LinkedHashMap<>();
        final List<StartupTask> slowest = new ArrayList<>(), failed = new ArrayList<>();
        int completed, errors;

        StartupDiagnostics snapshot() { return new StartupDiagnostics(this); }

        boolean signal(String payload) {
            if (payload.startsWith("AGENT ") && payload.matches("AGENT (forge|neoforge|quilt|fabric|vanilla)")) {
                loader = payload.substring(6);
                return true;
            }
            if (payload.equals("UNAVAILABLE MOD")) return unavailable.add(StartupTask.Kind.MOD);
            if (payload.equals("UNAVAILABLE RESOURCE")) return unavailable.add(StartupTask.Kind.RESOURCE);
            return false;
        }

        boolean record(StartupTask value) {
            boolean first = observed.add(value.kind);
            if (value.kind != StartupTask.Kind.MOD) return first;
            if (value.isActive()) {
                active.put(value.token, value);
            } else {
                active.remove(value.token);
                completed++;
                if (value.errorClass != null) {
                    errors++;
                    if (failed.size() == 32) failed.remove(0);
                    failed.add(value);
                }
                int pos = 0;
                while (pos < slowest.size() && slowest.get(pos).durationUs >= value.durationUs) pos++;
                if (pos < 32) {
                    slowest.add(pos, value);
                    if (slowest.size() > 32) slowest.remove(32);
                }
            }
            return true;
        }
    }
}
