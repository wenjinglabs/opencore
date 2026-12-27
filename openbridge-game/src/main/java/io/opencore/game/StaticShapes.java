package io.opencore.game;

import java.util.concurrent.atomic.LongAdder;

/** Memoizes only a pure face coverage test in the game's static shape builder.
 * No BlockState, position, player, world, or mod-provided predicate is a key. */
public final class StaticShapes {
    private StaticShapes() {}
    static final LongAdder hits = new LongAdder(), reads = new LongAdder();
    private static final boolean enabled = Boolean.parseBoolean(
            System.getProperty("opencore.game.staticShapes", "true"));
    private static final ThreadLocal<Boolean> inside = new ThreadLocal<>();
    private static volatile Table table = enabled ? new Table() : null;
    private static volatile Object onlySecond;

    public static void enter() {
        if (table == null) return;
        if (onlySecond == null) {
            StartupCache.start();
            try {
                onlySecond = Class.forName("net.minecraft.class_247")
                        .getField("field_16893").get(null);
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unavailable) {
                table = null;
                return;
            }
        }
        inside.set(Boolean.TRUE);
    }

    public static void leave() {
        if (table != null) inside.set(Boolean.FALSE);
    }

    private static boolean vanilla(Object shape) {
        if (shape == null) return false;
        return switch (shape.getClass().getName()) {
            case "net.minecraft.class_245", "net.minecraft.class_249", "net.minecraft.class_263" -> true;
            default -> false;
        };
    }

    public static int lookup(Object left, Object right, Object rule) {
        Table t = table;
        if (t == null || rule != onlySecond || inside.get() != Boolean.TRUE
                || !vanilla(left) || !vanilla(right)) return -1;
        reads.increment();
        int result = t.find(left, right);
        if (result >= 0) hits.increment();
        return result;
    }

    public static void remember(Object left, Object right, Object rule, boolean result) {
        Table t = table;
        if (t != null && rule == onlySecond && inside.get() == Boolean.TRUE
                && vanilla(left) && vanilla(right)) t.put(left, right, result);
    }

    static void finish() {
        table = null;
        inside.remove();
    }

    // A collision evicts the old pair. Both original references must still match.
    static final class Table {
        private static final int SLOTS = 4096;
        private final Object[] first = new Object[SLOTS], second = new Object[SLOTS];
        private final boolean[] result = new boolean[SLOTS];

        private static int slot(Object a, Object b) {
            return (System.identityHashCode(a) * 31 + System.identityHashCode(b)) & (SLOTS - 1);
        }

        synchronized int find(Object a, Object b) {
            int i = slot(a, b);
            if (first[i] != a || second[i] != b) return -1;
            return result[i] ? 1 : 0;
        }

        synchronized void put(Object a, Object b, boolean value) {
            int i = slot(a, b);
            first[i] = a;
            second[i] = b;
            result[i] = value;
        }
    }
}
