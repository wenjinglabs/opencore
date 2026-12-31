package io.opencore.optimizer;

import java.lang.instrument.Instrumentation;

/**
 * Lightweight, loader-agnostic Java agent for Minecraft on Android/HotSpot.
 *
 * <p>Runs in {@code premain} before the game main class and applies safe
 * startup/render/thread-pool tuning that cannot be changed after JVM start:</p>
 * <ul>
 *   <li>disables LWJGL per-call validation overhead ({@code org.lwjgl.util.NoChecks})</li>
 *   <li>defaults AWT to headless mode (avoids unused AWT initialization)</li>
 *   <li>tunes {@code ForkJoinPool.commonPool} parallelism for chunk meshing and
 *       other parallel game work (host-configurable, respects explicit properties)</li>
 * </ul>
 *
 * <p>Default tuning respects explicit properties. Core can enable version-pinned startup hooks.
 * The optional startup profiler instruments selected loader calls only.</p>
 */
public final class OptimizerAgent {
    private OptimizerAgent() {
    }

    public static void premain(String args, Instrumentation instrumentation) {
        if ("observe".equals(args)) {
            installProbes(instrumentation, false);
            return;
        }
        OptimizerConfig config = OptimizerConfig.parse(args);
        String summary = apply(config);
        try {
            if (Boolean.getBoolean("opencore.optimizer.memory")) {
                boolean directMemory = false;
                try {
                    directMemory = Boolean.getBoolean("opencore.optimizer.directMemory");
                } catch (RuntimeException | LinkageError ignored) {
                    // Secondary diagnostic is optional; preserve heap-only.
                }
                if (directMemory) HeapReporter.start(true);
                else HeapReporter.start();
            }
        } catch (RuntimeException | LinkageError ignored) {
            // Optional diagnostics must never prevent a game from starting.
        }
        try {
            if (Boolean.getBoolean("opencore.startup.profile")) StartupProfile.start(instrumentation);
        } catch (Exception | LinkageError ignored) {
            System.err.println("[opencore-startup] profiler unavailable");
        }
        if (System.getProperty("opencore.startup.instance") != null) installProbes(instrumentation, true);
        if (config.verbose) {
            System.err.println("[opencore-optimizer] " + summary);
        }
    }

    private static void installProbes(Instrumentation instrumentation, boolean allowCache) {
        try {
            String loader = System.getProperty("opencore.startup.loader", "fabric");
            if (StartupItems.ENABLED) StartupMonitor.install(instrumentation, loader);
            if ("fabric".equals(loader)) StartupHooks.install(instrumentation, allowCache);
        } catch (Exception | LinkageError ignored) {
            System.err.println("[opencore-startup] probes unavailable");
        }
    }

    static String apply(OptimizerConfig config) {
        StringBuilder summary = new StringBuilder();
        if (config.headless) {
            summary.append(setIfAbsent("java.awt.headless", "true") ? "headless=on " : "headless=kept ");
        }
        if (config.lwjglNoChecks) {
            boolean applied = setIfAbsent("org.lwjgl.util.NoChecks", "true");
            summary.append(applied ? "lwjglNoChecks=on " : "lwjglNoChecks=kept ");
        }
        int parallelism = config.resolvedParallelism(Runtime.getRuntime().availableProcessors());
        if (parallelism > 0) {
            boolean applied = setIfAbsent(
                "java.util.concurrent.ForkJoinPool.common.parallelism",
                Integer.toString(parallelism)
            );
            if (applied) {
                summary.append("fjpParallelism=").append(parallelism).append(' ');
            } else {
                summary.append("fjpParallelism=kept ");
            }
        }
        long maxBytes = Runtime.getRuntime().maxMemory();
        if (maxBytes > 0 && maxBytes < Long.MAX_VALUE) {
            summary.append("maxHeap=").append(maxBytes / (1024L * 1024L)).append("MB");
        }
        summary.append(" cpus=").append(Runtime.getRuntime().availableProcessors());
        try {
            StringBuilder gcNames = new StringBuilder();
            for (java.lang.management.GarbageCollectorMXBean gc
                    : java.lang.management.ManagementFactory.getGarbageCollectorMXBeans()) {
                if (gcNames.length() > 0) {
                    gcNames.append('/');
                }
                gcNames.append(gc.getName());
            }
            if (gcNames.length() > 0) {
                summary.append(" gc=").append(gcNames);
            }
        } catch (Throwable ignored) {
            // java.management may be absent from a trimmed runtime image.
        }
        return summary.toString().trim();
    }

    private static boolean setIfAbsent(String key, String value) {
        if (System.getProperty(key) != null) {
            return false;
        }
        try {
            System.setProperty(key, value);
            return true;
        } catch (SecurityException ignored) {
            return false;
        }
    }
}
