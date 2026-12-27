package io.opencore.core;

import java.util.*;

/** Per-launch policy. Changing a builder cannot affect an active session. */
public final class StartupOptions {
    public static final StartupOptions DEFAULT = new Builder().build();
    public final boolean details, estimates, checkpoints, standaloneProbes;
    public final int refreshMs, sampleMs, stallMs, recentLimit;
    public final String historyKey;
    public final Map<String, String> classNames;
    public final ClassMappings.Mode mappings;
    public final QuickPlay quickPlay;

    private StartupOptions(Builder b) {
        details = b.details;
        standaloneProbes = b.standaloneProbes;
        estimates = b.estimates;
        checkpoints = b.checkpoints;
        refreshMs = range(b.refreshMs, 40, 5000);
        sampleMs = range(b.sampleMs, 0, 5000);
        stallMs = b.stallMs == 0 ? 0 : range(b.stallMs, 100, 600000);
        recentLimit = range(b.recentLimit, 0, 128);
        if (b.historyKey == null || b.historyKey.length() > 256) throw new IllegalArgumentException("historyKey");
        historyKey = b.historyKey;
        mappings = b.mappings;
        quickPlay = b.quickPlay;
        classNames = Collections.unmodifiableMap(new HashMap<>(b.classNames));
    }

    private static int range(int value, int min, int max) {
        if (value < min || value > max) throw new IllegalArgumentException("Expected " + min + ".." + max);
        return value;
    }

    public static final class Builder {
        private boolean details = true, estimates = true, checkpoints = true, standaloneProbes;
        private int refreshMs = 125, sampleMs = 125, stallMs = 3000, recentLimit = 16;
        private Map<String, String> classNames = Collections.emptyMap();
        private String historyKey = "";
        private QuickPlay quickPlay = QuickPlay.OFF;
        public Builder quickPlay(QuickPlay target) { quickPlay = Objects.requireNonNull(target); return this; }
        private ClassMappings.Mode mappings = ClassMappings.Mode.AUTO;
        /** Attach just the startup observer when LaunchConfig.optimizer is absent. x64 only. */
        public Builder standaloneProbes(boolean value) { standaloneProbes = value; return this; }
        public Builder details(boolean value) { details = value; return this; }
        public Builder estimates(boolean value) { estimates = value; return this; }
        public Builder checkpoints(boolean value) { checkpoints = value; return this; }
        public Builder refreshMs(int value) { refreshMs = value; return this; }
        public Builder sampleMs(int value) { sampleMs = value; return this; }
        public Builder stallMs(int value) { stallMs = value; return this; }
        public Builder recentLimit(int value) { recentLimit = value; return this; }
        public Builder historyKey(String value) { historyKey = value; return this; }
        public Builder mappings(ClassMappings.Mode value) { mappings = Objects.requireNonNull(value); return this; }
        public Builder classNames(Map<String, String> value) { classNames = Objects.requireNonNull(value); return this; }
        public StartupOptions build() { return new StartupOptions(this); }
    }
}
