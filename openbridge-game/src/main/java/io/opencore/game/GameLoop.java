package io.opencore.game;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import static io.opencore.openbridge.GameProtocol.*;

/** All hooks run on the Minecraft client thread. Reflection is limited to the reporting boundary. */
public final class GameLoop {
    private static final FrameWindow window = new FrameWindow();
    private static final LoadController control = new LoadController();
    private static final int[] report = new int[REPORT_SIZE];
    private static Method exchange;
    private static Field world, screen;
    private static boolean disabled;
    private static boolean playing;
    private static int scan;
    private static int ambientOmitted;
    private static int lastStage = -1;

    private GameLoop() {}

    public static void frame(Object client) {
        if (disabled || !window.record(System.nanoTime())) return;
        try {
            if (exchange == null) {
                // Fabric's Knot loader and the javaagent have different class identities.
                Class<?> facade = Class.forName("io.opencore.openbridge.SystemBridge", true,
                        ClassLoader.getSystemClassLoader());
                exchange = facade.getMethod("gameExchange", int[].class);
                world = client.getClass().getField("field_1687");
                screen = client.getClass().getField("field_1755");
            }
            int stage = world.get(client) == null ? MENU : screen.get(client) == null ? PLAYING : SCREEN;
            Runtime jvm = Runtime.getRuntime();
            int used = (int) ((jvm.totalMemory() - jvm.freeMemory()) >> 20);
            int limit = (int) (jvm.maxMemory() >> 20);
            report[ABI] = VERSION;
            report[REVISION] = control.revision;
            report[MODE] = control.mode;
            report[STAGE] = stage;
            report[LEVEL] = control.level;
            report[FRAMES] = window.frames;
            report[MILLIS] = window.millis;
            report[P95_US] = window.p95Micros;
            report[USED_MIB] = used;
            report[MAX_MIB] = limit;
            report[SWITCHES] = control.transitions;
            int[] command = (int[]) exchange.invoke(null, (Object) report);
            int p95 = stage == lastStage ? window.p95Micros : 0;
            if (!control.apply(command, stage, p95, used, limit)) {
                disable("unavailable");
                return;
            }
            playing = stage == PLAYING && control.mode != OFF;
            if (lastStage != stage) {
                System.out.println("[opencore-game] stage=" + stage + " applied=" + control.revision
                        + " mode=" + control.mode + " level=" + control.level);
                lastStage = stage;
            }
        } catch (ReflectiveOperationException | RuntimeException | LinkageError failure) {
            disable(failure.getClass().getSimpleName());
        } finally {
            window.clear();
        }
    }

    private static void disable(String reason) {
        disabled = true;
        playing = false;
        control.reset();
        System.err.println("[opencore-game] vanilla fallback: " + reason);
    }

    static void count(int index, int amount) {
        if (report[index] <= Integer.MAX_VALUE - amount) report[index] += amount;
    }

    public static void beginScan() { ++scan; }

    public static boolean queue(java.util.List<Object> pending, Object section) {
        if (defer(control.level, scan, pending.size())) {
            count(DEFERRED, 1);
            return false;
        }
        return pending.add(section);
    }

    // Only background candidates are batched. The caller leaves unscheduled
    // sections dirty. Every eighth scan is unrestricted to avoid starvation.
    static boolean defer(int level, int pass, int accepted) {
        return level > 0 && (pass & 7) != 0 && accepted >= (level == 2 ? 8 : 20);
    }

    public static int sortDivisor(int original) {
        if (control.level == 0) return original;
        count(SORT_PASSES, 1);
        return control.level == 2 ? 24 : 16;
    }

    public static int ambient(int original) {
        // The loop bound is read on every iteration, including the final check.
        // Remember only the latest difference and publish once on method return.
        int samples = control.level < 2 ? original : (original + 1) / 2;
        ambientOmitted = original - samples;
        return samples;
    }

    public static void finishAmbientTick() {
        count(AMBIENT_SAVED, ambientOmitted);
        ambientOmitted = 0;
    }

    public static double shadow(double original) {
        if (control.level < 2) return original;
        count(SHADOW_CHECKS, 1);
        return 144.0;
    }

    public static java.util.ArrayList<Object> staging() {
        return playing ? StagingList.acquire() : new java.util.ArrayList<>();
    }
}
