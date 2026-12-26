package io.opencore.game;

import java.util.Arrays;

/** Render-thread only. Half-millisecond buckets, capped at a 100 ms tail. */
final class FrameWindow {
    private final int[] bins = new int[201];
    private long start, last;
    int frames;
    int millis;
    int p95Micros;
    private boolean initialized;

    boolean record(long now) {
        if (!initialized) {
            start = last = now;
            initialized = true;
            return false;
        }
        long duration = now - last;
        last = now;
        if (duration > 0) {
            int bucket = (int) Math.min(200, 1 + (duration - 1) / 500000);
            ++bins[bucket];
            ++frames;
        }
        if (now - start < 500000000L) return false;
        millis = (int) Math.min(Integer.MAX_VALUE, (now - start) / 1000000L);
        int rank = frames - frames / 20;
        for (int i = 1; i < bins.length; ++i) {
            rank -= bins[i];
            if (rank <= 0) {
                p95Micros = i * 500;
                break;
            }
        }
        return true;
    }

    void clear() {
        Arrays.fill(bins, 0);
        frames = 0;
        start = last;
    }
}
