/* Render-thread owned. Optional telemetry, independent of frame pacing. */
#ifndef OPENCORE_FRAME_LOAD_H
#define OPENCORE_FRAME_LOAD_H

typedef struct {
    int64_t wall_start, cpu_start, swap_ns;
    int64_t next_probe_ns, probe_ns, fence_insert_ns;
    int64_t completed[12]; /* Up to 1.5 seconds of sparse observations. */
    unsigned int submitted, missed[12], cursor;
    int fences;  /* 0 unknown, -1 unsupported, 1 GLES 3 */
    GLsync fence;
} OcFrameLoad;

static int64_t render_cpu_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &ts) != 0) return 0;
    return (int64_t)ts.tv_sec * 1000000000LL + ts.tv_nsec;
}

static void frame_load_discard(OcFrameLoad *load) {
    if (load->fence) glDeleteSync(load->fence);
    memset(load, 0, sizeof(*load));
}

/* Poll last frame's command stream with a zero timeout. Never flush or wait
 * for a result. A pending fence is a backlog signal, not GPU utilization. */
static int64_t monotonic_ns(void);

static int64_t frame_load_probe(OcFrameLoad *load, int64_t start) {
    if (load->fences <= 0 || (!load->fence && start < load->next_probe_ns)) return start;
    if (load->fence) {
        GLenum state = glClientWaitSync(load->fence, 0, 0);
        glDeleteSync(load->fence);
        load->fence = NULL;
        int64_t end = monotonic_ns();
        int64_t cost = end > start ? end - start : 0;
        load->probe_ns += cost;
        if (state == GL_WAIT_FAILED) {
            load->fences = -1;
            memset(load->completed, 0, sizeof(load->completed));
            return end;
        }
        unsigned int index = load->cursor++ % 12;
        load->completed[index] = end;
        load->missed[index] = state == GL_TIMEOUT_EXPIRED;
        /* A timeout of zero does not make the driver call free. Limit duty
         * cycle to ~0.1% on slow drivers. Keep CPU sampling independent. */
        int64_t elapsed = load->fence_insert_ns + cost;
        int64_t cooldown = elapsed > 2000000 ? 2000000000LL : elapsed * 1000;
        load->next_probe_ns = end + (cooldown > 120000000 ? cooldown : 120000000);
        return end;
    }
    load->fence = glFenceSync(GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
    if (!load->fence) load->fences = -1;
    int64_t end = monotonic_ns();
    load->fence_insert_ns = end > start ? end - start : 0;
    load->probe_ns += load->fence_insert_ns;
    return end;
}

static int frame_load_ratio(int64_t part, int64_t total) {
    if (part <= 0) return 0;
    if (part >= total) return 1000;
    return (int)(part * 1000 / total);
}
#endif
