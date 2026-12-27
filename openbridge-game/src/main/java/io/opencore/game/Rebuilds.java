package io.opencore.game;

import java.util.IdentityHashMap;
import java.util.concurrent.atomic.LongAdder;

/** A dirty bit and a queued task are different things. Never skip an upgrade,
 * a new dirty generation, or an edit to an in-flight section in a later scan. */
public final class Rebuilds {
    private Rebuilds() {}
    private static final boolean enabled = Boolean.parseBoolean(
            System.getProperty("opencore.game.mergeRebuilds", "true"));
    static final LongAdder marks = new LongAdder();
    static final Batch batch = new Batch();
    static volatile boolean active;

    public static boolean merge(boolean dirty, boolean urgent, boolean requestUrgent) {
        if (!enabled || !active || !dirty || (requestUrgent && !urgent)) return false;
        marks.increment();
        return true;
    }

    static final class Batch {
        private final IdentityHashMap<Object, Boolean> accepted = new IdentityHashMap<>();
        private Object list;
        int duplicates;

        void clear() {
            if (!accepted.isEmpty()) accepted.clear();
            list = null;
        }

        boolean duplicate(Object queue, Object section) {
            if (!active || !enabled) return false;
            if (queue != list) {
                clear();
                list = queue;
            }
            if (accepted.containsKey(section)) {
                if (duplicates < Integer.MAX_VALUE) ++duplicates;
                return true;
            }
            // Skip tracking further unique entries on exceptionally large scans.
            if (accepted.size() < 1024) accepted.put(section, Boolean.TRUE);
            return false;
        }
    }
}
