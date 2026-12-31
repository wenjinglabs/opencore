/*
 * opencore clean-room surface handoff bridge (Apache-2.0).
 *
 * Keeps EGL/GL ownership off the Android main thread: this bridge only stores
 * the ANativeWindow* and dimensions under a mutex so the game render thread can
 * safely acquire its own reference and own its EGLSurface without races or
 * EGL_BAD_NATIVE_WINDOW.
 */
#include "opencore_bridge.h"
#include <android/log.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <dirent.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>

#define TAG "opencore-surface"

static pthread_mutex_t g_surface_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t g_surface_ready = PTHREAD_COND_INITIALIZER_MONOTONIC_NP;
static ANativeWindow *g_window = NULL;
static int g_phys_width = 0;
static int g_phys_height = 0;
static unsigned long long g_generation = 0;
/* Publish availability + generation only, never a borrowed window pointer.
 * Writers hold g_surface_lock; acquire still takes the lock to own a ref. */
static atomic_ullong g_ready_generation = 0;
static float g_render_scale = -1.0f;
static atomic_int g_refresh_millihz = 60000;

JNIEXPORT void JNICALL Java_io_opencore_core_Native_nativeDisplayRefreshRate(
    JNIEnv *env, jobject thiz, jfloat hz) {
    (void)env;
    (void)thiz;
    if (hz >= 1.0f && hz <= 1000.0f) {
        atomic_store_explicit(&g_refresh_millihz, (int)(hz * 1000.0f + 0.5f), memory_order_relaxed);
    }
}

int opencore_surface_refresh_millihz(void) {
    return atomic_load_explicit(&g_refresh_millihz, memory_order_relaxed);
}

/* OPENCORE_RENDER_SCALE in [0.5, 1.0] scales the EGL buffer; SurfaceFlinger
 * upscales it to the physical SurfaceView. Caller must hold g_surface_lock. */
static float render_scale_locked(void) {
    if (g_render_scale < 0.0f) {
        float scale = 1.0f;
        const char *value = getenv("OPENCORE_RENDER_SCALE");
        if (value != NULL && value[0] != '\0') {
            char *end = NULL;
            float parsed = strtof(value, &end);
            if (end != value && parsed > 0.0f && parsed < 1.0e9f) {
                if (parsed < 0.5f) parsed = 0.5f;
                if (parsed > 1.0f) parsed = 1.0f;
                scale = parsed;
            }
        }
        g_render_scale = scale;
    }
    return g_render_scale;
}

static int scale_dimension(int physical, float scale) {
    if (physical <= 0) {
        return 0;
    }
    int scaled = (int)((float)physical * scale + 0.5f);
    return scaled > 0 ? scaled : 1;
}

JNIEXPORT jboolean JNICALL Java_io_opencore_core_Native_nativeAttachSurface(
    JNIEnv *env, jobject thiz, jobject surface, jint width, jint height) {
    (void)thiz;
    ANativeWindow *next = NULL;
    int next_w = 0;
    int next_h = 0;
    if (surface != NULL) {
        next = ANativeWindow_fromSurface(env, surface);
        if (next == NULL) {
            __android_log_print(ANDROID_LOG_WARN, TAG, "ANativeWindow_fromSurface failed");
            return JNI_FALSE;
        }
        next_w = width > 0 ? (int)width : (int)ANativeWindow_getWidth(next);
        next_h = height > 0 ? (int)height : (int)ANativeWindow_getHeight(next);
    }

    pthread_mutex_lock(&g_surface_lock);
    ANativeWindow *prev = g_window;
    g_window = next;
    g_phys_width = next_w;
    g_phys_height = next_h;
    g_generation++;
    atomic_store_explicit(&g_ready_generation, next != NULL ? g_generation : 0,
        memory_order_release);
    if (next != NULL) pthread_cond_broadcast(&g_surface_ready);
    pthread_mutex_unlock(&g_surface_lock);

    if (prev != NULL) {
        ANativeWindow_release(prev);
    }
    return next != NULL ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL Java_io_opencore_core_Native_nativeDetachSurface(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    pthread_mutex_lock(&g_surface_lock);
    ANativeWindow *prev = g_window;
    g_window = NULL;
    g_phys_width = 0;
    g_phys_height = 0;
    g_generation++;
    atomic_store_explicit(&g_ready_generation, 0, memory_order_release);
    pthread_mutex_unlock(&g_surface_lock);

    if (prev != NULL) {
        ANativeWindow_release(prev);
    }
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeTuneRenderThread(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    int tuned = 0;
    DIR *tasks = opendir("/proc/self/task");
    if (tasks == NULL) {
        return 0;
    }
    struct dirent *entry;
    while ((entry = readdir(tasks)) != NULL) {
        if (entry->d_name[0] < '0' || entry->d_name[0] > '9') {
            continue;
        }
        char path[64];
        snprintf(path, sizeof(path), "/proc/self/task/%s/comm", entry->d_name);
        FILE *file = fopen(path, "r");
        if (file == NULL) {
            continue;
        }
        char name[64] = "";
        char *read = fgets(name, sizeof(name), file);
        fclose(file);
        if (read == NULL) {
            continue;
        }
        size_t len = strlen(name);
        while (len > 0 && (name[len - 1] == '\n' || name[len - 1] == '\r')) {
            name[--len] = '\0';
        }
        if (strcmp(name, "Render thread") != 0) {
            continue;
        }
        int tid = atoi(entry->d_name);
        if (tid <= 0) {
            continue;
        }
        if (setpriority(PRIO_PROCESS, (id_t)tid, -4) == 0) {
            tuned++;
            __android_log_print(ANDROID_LOG_INFO, TAG, "boosted %s tid=%d priority=-4", name, tid);
        } else {
            __android_log_print(ANDROID_LOG_WARN, TAG, "setpriority failed for %s tid=%d", name, tid);
        }
    }
    closedir(tasks);
    return tuned;
}

JNIEXPORT jboolean JNICALL Java_io_opencore_core_Native_nativeSwapBuffers(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    void *ctx = opencore_egl_get_current_context();
    if (ctx == NULL) {
        return JNI_FALSE;
    }
    opencore_egl_swap_buffers(ctx);
    return JNI_TRUE;
}

/* Return zero on timeout. A stable generation lets the render thread reuse
 * its existing ANativeWindow reference without acquiring another each frame. */
unsigned long long opencore_surface_wait(int timeout_ms) {
    /* Stable frames only need the generation. A concurrent attach/detach may
     * change it immediately after this observation, just as after unlocking
     * below. The render thread owns its bound window reference independently. */
    unsigned long long generation = atomic_load_explicit(&g_ready_generation,
        memory_order_acquire);
    if (generation != 0) return generation;

    /* Zero means unavailable (or generation wraparound). Recheck under the
     * same lock as publication before waiting to avoid a lost attach wakeup. */
    pthread_mutex_lock(&g_surface_lock);
    if (g_window == NULL && timeout_ms > 0) {
        struct timespec deadline;
        clock_gettime(CLOCK_MONOTONIC, &deadline);
        deadline.tv_sec += timeout_ms / 1000;
        deadline.tv_nsec += (timeout_ms % 1000) * 1000000L;
        if (deadline.tv_nsec >= 1000000000L) {
            deadline.tv_sec++;
            deadline.tv_nsec -= 1000000000L;
        }
        while (g_window == NULL) {
            if (pthread_cond_timedwait(&g_surface_ready, &g_surface_lock, &deadline) != 0) break;
        }
    }
    generation = g_window != NULL ? g_generation : 0;
    pthread_mutex_unlock(&g_surface_lock);
    return generation;
}

void *opencore_surface_window(void) {
    pthread_mutex_lock(&g_surface_lock);
    void *win = g_window;
    pthread_mutex_unlock(&g_surface_lock);
    return win;
}

void *opencore_surface_acquire(unsigned long long *gen_out, int *width_out, int *height_out) {
    pthread_mutex_lock(&g_surface_lock);
    ANativeWindow *win = g_window;
    if (win != NULL) {
        ANativeWindow_acquire(win);
    }
    float scale = render_scale_locked();
    if (gen_out != NULL) *gen_out = g_generation;
    if (width_out != NULL) *width_out = scale_dimension(g_phys_width, scale);
    if (height_out != NULL) *height_out = scale_dimension(g_phys_height, scale);
    pthread_mutex_unlock(&g_surface_lock);
    return win;
}

void opencore_surface_release(void *window) {
    if (window != NULL) {
        ANativeWindow_release((ANativeWindow *)window);
    }
}

float opencore_surface_render_scale(void) {
    pthread_mutex_lock(&g_surface_lock);
    float scale = render_scale_locked();
    pthread_mutex_unlock(&g_surface_lock);
    return scale;
}

void opencore_surface_map_pointer(float x, float y, float *out_x, float *out_y) {
    float mapped_x = x;
    float mapped_y = y;
    pthread_mutex_lock(&g_surface_lock);
    float scale = render_scale_locked();
    int logical_w = scale_dimension(g_phys_width, scale);
    int logical_h = scale_dimension(g_phys_height, scale);
    if (g_phys_width > 0 && logical_w > 0) {
        mapped_x = x * (float)logical_w / (float)g_phys_width;
    }
    if (g_phys_height > 0 && logical_h > 0) {
        mapped_y = y * (float)logical_h / (float)g_phys_height;
    }
    pthread_mutex_unlock(&g_surface_lock);
    if (out_x != NULL) *out_x = mapped_x;
    if (out_y != NULL) *out_y = mapped_y;
}

/* Dimensions are one observation: a resize or detach cannot split them.
 * Keep window ownership and readiness independent of this size-only query. */
#ifdef OPENCORE_EXPERIMENTAL_SURFACE_READY
/* Internal JVM launch wait only. Uses the same mutex/monotonic condition
 * as actual surface attach, but waits for the old launch width predicate,
 * not merely a non-NULL window. Height may be zero, as before: launcher
 * independently applies its height fallback. No window/ref leaves lock. */
void opencore_surface_wait_size(int timeout_ms, int *width, int *height) {
    pthread_mutex_lock(&g_surface_lock);
    /* Preserve one-time OPENCORE_RENDER_SCALE evaluation at the launch
     * sizing query, after launch environment setup (even if detached). */
    float scale = render_scale_locked();
    if (scale_dimension(g_phys_width, scale) <= 0 && timeout_ms > 0) {
        struct timespec deadline;
        if (clock_gettime(CLOCK_MONOTONIC, &deadline) == 0) {
            deadline.tv_sec += timeout_ms / 1000;
            deadline.tv_nsec += (timeout_ms % 1000) * 1000000L;
            if (deadline.tv_nsec >= 1000000000L) {
                deadline.tv_sec++;
                deadline.tv_nsec -= 1000000000L;
            }
            /* Invalid-size attaches and spurious wakes do not restart
             * the deadline or falsely satisfy the launch width predicate. */
            while (scale_dimension(g_phys_width, scale) <= 0) {
                if (pthread_cond_timedwait(&g_surface_ready, &g_surface_lock, &deadline) != 0)
                    break;
            }
        }
    }
    /* Exactly one coherent locked pair at predicate/timeout. No generation
     * or ANativeWindow ownership changes. Attachment may change afterwards
     * just as any prior size observation. */
    if (width != NULL) *width = scale_dimension(g_phys_width, scale);
    if (height != NULL) *height = scale_dimension(g_phys_height, scale);
    pthread_mutex_unlock(&g_surface_lock);
}

#endif
void opencore_surface_size(int *width, int *height) {
    pthread_mutex_lock(&g_surface_lock);
    float scale = render_scale_locked();
    if (width != NULL) *width = scale_dimension(g_phys_width, scale);
    if (height != NULL) *height = scale_dimension(g_phys_height, scale);
    pthread_mutex_unlock(&g_surface_lock);
}

int opencore_surface_width(void) {
    pthread_mutex_lock(&g_surface_lock);
    int w = scale_dimension(g_phys_width, render_scale_locked());
    pthread_mutex_unlock(&g_surface_lock);
    return w;
}

int opencore_surface_height(void) {
    pthread_mutex_lock(&g_surface_lock);
    int h = scale_dimension(g_phys_height, render_scale_locked());
    pthread_mutex_unlock(&g_surface_lock);
    return h;
}
