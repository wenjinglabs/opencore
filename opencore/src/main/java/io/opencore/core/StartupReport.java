package io.opencore.core;

import java.util.Map;
import java.util.Objects;

/**
 * An opt-in, local numeric export of a startup observation.
 *
 * <p>This format deliberately excludes game logs, accounts, instance IDs, paths,
 * mod/class/task names, resource names and device identifiers. It performs no I/O
 * and does not upload anything. Timing can still characterize a workload; a host
 * must let the user review and separately decide whether to share it.
 * The caller supplies observer data, not authenticated clock provenance. Phase
 * totals may be partial. READY and PLAYING do not certify
 * physical frame presentation, a verified game world, or modpack compatibility.</p>
 */
public final class StartupReport {
    private static final long MAX_SAFE_JSON_INTEGER = 9_007_199_254_740_991L;

    private StartupReport() {}

    /** Versioned JSON using only fixed field names, enum values and bounded numbers. */
    public static String encode(StartupProgress progress) {
        Objects.requireNonNull(progress, "progress");
        long elapsed = progress.elapsedMs;
        if (elapsed < 0 || elapsed > MAX_SAFE_JSON_INTEGER || progress.phaseElapsedMs < 0 || progress.phaseElapsedMs > elapsed
                || progress.idleMs < 0 || progress.idleMs > elapsed)
            throw new IllegalArgumentException("Invalid startup timing");

        // Reject invalid numeric ranges but allow partial phase totals.
        // Exact JSON integers remain interoperable with JavaScript consumers.
        long remaining = elapsed;
        for (Map.Entry<StartupProgress.Phase, Long> entry : progress.phaseTimesMs.entrySet()) {
            Long duration = entry.getValue();
            if (duration == null || duration < 0 || duration > remaining
                    || (entry.getKey() == progress.phase && duration < progress.phaseElapsedMs))
                throw new IllegalArgumentException("Invalid startup phase timing");
            remaining -= duration;
        }

        StringBuilder out = new StringBuilder(384);
        out.append("{\"schema_version\":1,\"kind\":\"startup_observation\",")
                .append("\"clock\":\"monotonic_elapsed_ms\",\"phase\":\"")
                .append(progress.phase.name()).append("\",\"elapsed_ms\":")
                .append(elapsed).append(",\"phase_elapsed_ms\":").append(progress.phaseElapsedMs)
                .append(",\"idle_ms\":").append(progress.idleMs)
                .append(",\"stalled\":").append(progress.stalled).append(",\"phase_times_ms\":{");
        boolean first = true;
        for (Map.Entry<StartupProgress.Phase, Long> entry : progress.phaseTimesMs.entrySet()) {
            if (!first) out.append(',');
            first = false;
            out.append('"').append(entry.getKey().name()).append("\":").append(entry.getValue());
        }
        return out.append("}}").toString();
    }
}
