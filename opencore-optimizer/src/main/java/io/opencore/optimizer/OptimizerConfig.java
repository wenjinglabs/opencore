package io.opencore.optimizer;

import java.util.Locale;

/**
 * Parsed options for the OpenCore game-JVM optimization agent.
 *
 * <p>Options are passed as a semicolon- or comma-separated {@code key=value}
 * list after the agent jar path, e.g.
 * {@code -javaagent:/path/opencore-optimizer.jar=headless=true;parallelism=auto}.</p>
 */
public final class OptimizerConfig {
    public static final int MAX_PARALLELISM = 64;

    public final boolean headless;
    public final boolean lwjglNoChecks;
    /** {@code 0} disables tuning, {@code < 0} means auto, positive is explicit. */
    public final int parallelism;
    public final boolean verbose;

    public OptimizerConfig(boolean headless, boolean lwjglNoChecks, int parallelism, boolean verbose) {
        this.headless = headless;
        this.lwjglNoChecks = lwjglNoChecks;
        this.parallelism = parallelism;
        this.verbose = verbose;
    }

    public static OptimizerConfig defaults() {
        return new OptimizerConfig(true, true, -1, false);
    }

    public static OptimizerConfig parse(String args) {
        boolean headless = true;
        boolean lwjglNoChecks = true;
        int parallelism = -1;
        boolean verbose = false;
        if (args != null && !args.trim().isEmpty()) {
            for (String rawPart : args.split("[;,]")) {
                String part = rawPart.trim();
                if (part.isEmpty()) {
                    continue;
                }
                int separator = part.indexOf('=');
                if (separator <= 0) {
                    continue;
                }
                String key = part.substring(0, separator).trim().toLowerCase(Locale.ROOT);
                String value = part.substring(separator + 1).trim();
                switch (key) {
                    case "headless":
                        headless = parseBoolean(value, headless);
                        break;
                    case "lwjglnochecks":
                    case "lwjgl_no_checks":
                        lwjglNoChecks = parseBoolean(value, lwjglNoChecks);
                        break;
                    case "parallelism":
                        parallelism = parseParallelism(value, parallelism);
                        break;
                    case "verbose":
                        verbose = parseBoolean(value, verbose);
                        break;
                    default:
                        break;
                }
            }
        }
        return new OptimizerConfig(headless, lwjglNoChecks, parallelism, verbose);
    }

    /** Resolves the configured parallelism against the current CPU count. */
    public int resolvedParallelism(int availableProcessors) {
        if (parallelism == 0) {
            return 0;
        }
        if (parallelism > 0) {
            return Math.min(parallelism, MAX_PARALLELISM);
        }
        int cores = Math.max(1, availableProcessors);
        return Math.max(2, Math.min(4, cores - 1));
    }

    private static boolean parseBoolean(String value, boolean fallback) {
        String lowered = value.toLowerCase(Locale.ROOT);
        if ("true".equals(lowered) || "1".equals(lowered) || "yes".equals(lowered) || "on".equals(lowered)) {
            return true;
        }
        if ("false".equals(lowered) || "0".equals(lowered) || "no".equals(lowered) || "off".equals(lowered)) {
            return false;
        }
        return fallback;
    }

    private static int parseParallelism(String value, int fallback) {
        String lowered = value.toLowerCase(Locale.ROOT);
        if ("auto".equals(lowered)) {
            return -1;
        }
        if ("off".equals(lowered) || "none".equals(lowered) || "false".equals(lowered)) {
            return 0;
        }
        try {
            int parsed = Integer.parseInt(lowered);
            if (parsed == 0) {
                return 0;
            }
            if (parsed > 0 && parsed <= MAX_PARALLELISM) {
                return parsed;
            }
        } catch (NumberFormatException ignored) {
            // Keep fallback for malformed values.
        }
        return fallback;
    }
}
