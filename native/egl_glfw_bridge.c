/*
 * opencore clean-room EGL & GLFW input bridge (Apache-2.0).
 *
 * Implements standard Khronos EGL 1.4/1.5 context/surface lifecycle on the
 * game render thread backed by ANativeWindow from surface_bridge.c, plus a
 * lightweight GLFW callback/input dispatcher fed by input_bridge.c.
 */
#include "opencore_bridge.h"
#include <EGL/egl.h>
#include <GLES3/gl3.h>
#include <android/log.h>
#include <android/native_window.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "frame_load.h"

#define TAG "opencore-egl"
#define FRAME_STATS_WINDOW 300
#define FRAME_STATS_MAX_GAP_NS 5000000000LL

typedef struct {
    EGLContext context;
    EGLSurface surface;
    ANativeWindow *bound_window;
    unsigned long long bound_gen;
    int is_pbuffer;
    int is_main;
    int swap_interval;
    int interval_set;
    /* Zero when opt-in stats disabled. Immutable for this EGL lifetime. */
    unsigned long long stats_epoch;
    OcFrameLoad load;
} OcEglContext;

typedef void (*GlfwCharCb)(long long window, unsigned int codepoint);
typedef void (*GlfwCharModsCb)(long long window, unsigned int codepoint, int mods);
typedef void (*GlfwCursorEnterCb)(long long window, int entered);
typedef void (*GlfwCursorPosCb)(long long window, double x, double y);
typedef void (*GlfwKeyCb)(long long window, int key, int scancode, int action, int mods);
typedef void (*GlfwMouseBtnCb)(long long window, int button, int action, int mods);
typedef void (*GlfwScrollCb)(long long window, double xoff, double yoff);

static pthread_mutex_t g_egl_lock = PTHREAD_MUTEX_INITIALIZER;
static EGLDisplay g_display = EGL_NO_DISPLAY;
static EGLConfig g_config = NULL;
static int g_egl_initialized = 0;
static int g_gl4es_wired = 0;
static __thread OcEglContext *t_current_ctx = NULL;

/* Opt-in successful main-window submission intervals. The shared window is
 * protected by the existing EGL lock, never touched on disabled hot paths.
 * The environment is configured before the JVM/main context is created. */
static pthread_once_t g_frame_stats_once = PTHREAD_ONCE_INIT;
static int g_frame_stats_enabled;
static unsigned long long g_frame_stats_epoch = 1;
static const OcEglContext *g_frame_stats_owner;
static EGLSurface g_frame_stats_surface;
static unsigned long long g_frame_stats_generation;
static int g_frame_stats_count;
static int64_t g_frame_stats_last_ns;
static int64_t g_frame_stats_samples[FRAME_STATS_WINDOW];

static void frame_stats_read_env(void) {
    const char *value = getenv("OPENCORE_EGL_STATS");
    g_frame_stats_enabled = value != NULL && value[0] != '\0' &&
        strcmp(value, "0") != 0 && strcmp(value, "false") != 0 && strcmp(value, "off") != 0;
}

/* Caller owns g_egl_lock. Old samples are unreachable until count refills. */
static void frame_stats_clear_locked(void) {
    g_frame_stats_owner = NULL;
    g_frame_stats_surface = EGL_NO_SURFACE;
    g_frame_stats_generation = 0;
    g_frame_stats_count = 0;
    g_frame_stats_last_ns = 0;
}

static void frame_stats_reset(const OcEglContext *ctx) {
    if (ctx == NULL || ctx->stats_epoch == 0) return;
    pthread_mutex_lock(&g_egl_lock);
    if (g_frame_stats_owner == ctx) frame_stats_clear_locked();
    pthread_mutex_unlock(&g_egl_lock);
}

static void frame_stats_init_context(OcEglContext *ctx) {
    pthread_once(&g_frame_stats_once, frame_stats_read_env);
    if (!g_frame_stats_enabled) return;
    pthread_mutex_lock(&g_egl_lock);
    ctx->stats_epoch = g_frame_stats_epoch;
    if (g_frame_stats_owner == ctx) frame_stats_clear_locked();
    pthread_mutex_unlock(&g_egl_lock);
}

static int64_t monotonic_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        return 0;
    }
    return (int64_t)ts.tv_sec * 1000000000LL + (int64_t)ts.tv_nsec;
}

static int compare_i64(const void *lhs, const void *rhs) {
    int64_t left = *(const int64_t *)lhs;
    int64_t right = *(const int64_t *)rhs;
    return (left > right) - (left < right);
}

/* Only after an accepted non-pbuffer main swap. EGL/Surface observations
 * are opt-in and outside g_egl_lock; the existing render-owner contract still
 * applies. A later attach/detach is observed on the next submission. */
static void record_frame_stats(const OcEglContext *ctx, unsigned long long submitted_count,
                               int64_t now) {
    if (ctx->stats_epoch == 0) return;
    if (now <= 0 || ctx != t_current_ctx || !ctx->is_main || ctx->is_pbuffer ||
        ctx->surface == EGL_NO_SURFACE || ctx->bound_gen == 0 ||
        eglGetCurrentContext() != ctx->context ||
        eglGetCurrentSurface(EGL_DRAW) != ctx->surface ||
        opencore_surface_wait(0) != ctx->bound_gen) {
        frame_stats_reset(ctx);
        return;
    }
    pthread_mutex_lock(&g_egl_lock);
    if (ctx->stats_epoch != g_frame_stats_epoch || g_display == EGL_NO_DISPLAY) {
        if (g_frame_stats_owner == ctx) frame_stats_clear_locked();
        pthread_mutex_unlock(&g_egl_lock);
        return;
    }
    if (g_frame_stats_owner != ctx || g_frame_stats_surface != ctx->surface ||
        g_frame_stats_generation != ctx->bound_gen) {
        frame_stats_clear_locked();
        g_frame_stats_owner = ctx;
        g_frame_stats_surface = ctx->surface;
        g_frame_stats_generation = ctx->bound_gen;
    }
    if (g_frame_stats_last_ns > 0) {
        if (now <= g_frame_stats_last_ns || now - g_frame_stats_last_ns > FRAME_STATS_MAX_GAP_NS) {
            /* A discontinuity starts a new window, not a fabricated frame. */
            g_frame_stats_count = 0;
        } else {
            g_frame_stats_samples[g_frame_stats_count++] = now - g_frame_stats_last_ns;
            if (g_frame_stats_count == FRAME_STATS_WINDOW) {
                /* Count resets after the log, so sorting in place cannot
                 * affect a later sample and needs no second sample buffer. */
                qsort(g_frame_stats_samples, FRAME_STATS_WINDOW,
                      sizeof(g_frame_stats_samples[0]), compare_i64);
                int64_t total = 0;
                for (int i = 0; i < FRAME_STATS_WINDOW; i++) total += g_frame_stats_samples[i];
                double avg_ms = (double)total / (double)FRAME_STATS_WINDOW / 1e6;
                double p95_ms = (double)g_frame_stats_samples[(FRAME_STATS_WINDOW * 95 + 99) / 100 - 1] / 1e6;
                double min_ms = (double)g_frame_stats_samples[0] / 1e6;
                double max_ms = (double)g_frame_stats_samples[FRAME_STATS_WINDOW - 1] / 1e6;
                double fps = avg_ms > 0.0 ? 1000.0 / avg_ms : 0.0;
                /* Legacy log tokens: fps means successful submission rate,
                 * not display presentation. frames is the interval count. */
                __android_log_print(
                    ANDROID_LOG_INFO, TAG,
                    "stats#%llu frames=%d avg=%.2fms p95=%.2fms min=%.2fms max=%.2fms fps=%.1f",
                    submitted_count, FRAME_STATS_WINDOW, avg_ms, p95_ms, min_ms, max_ms, fps);
                g_frame_stats_count = 0;
            }
        }
    }
    g_frame_stats_last_ns = now;
    pthread_mutex_unlock(&g_egl_lock);
}

static pthread_mutex_t g_input_cb_lock = PTHREAD_MUTEX_INITIALIZER;
static long long g_showing_window = 0;
static int g_input_ready = 0;
/* The UI JNI query needs only this published flag, not cursor/callback state. */
static atomic_int g_grabbing = 0;
static double g_cursor_x = 0.0;
static double g_cursor_y = 0.0;
static GlfwCharCb g_char_cb = NULL;
static GlfwCharModsCb g_char_mods_cb = NULL;
static GlfwCursorEnterCb g_cursor_enter_cb = NULL;
static GlfwCursorPosCb g_cursor_pos_cb = NULL;
static GlfwKeyCb g_key_cb = NULL;
static GlfwMouseBtnCb g_mouse_btn_cb = NULL;
static GlfwScrollCb g_scroll_cb = NULL;

static void oc_get_main_fb_size(int *width, int *height) {
    int w, h;
    opencore_surface_size(&w, &h);
    if (width != NULL) *width = w > 0 ? w : 1280;
    if (height != NULL) *height = h > 0 ? h : 720;
}

static void *oc_egl_get_proc_address(const char *name) {
    void *sym = (void *)(uintptr_t)eglGetProcAddress(name);
    if (sym != NULL) {
        return sym;
    }
    return dlsym(RTLD_DEFAULT, name);
}

void opencore_egl_init_gl4es(void *set_getprocaddress_fn, void *set_getmainfbsize_fn) {
    typedef void (*SetGetProcAddrFn)(void *(*fn)(const char *));
    typedef void (*SetMainFbSizeFn)(void (*fn)(int *, int *));

    SetGetProcAddrFn set_gpa = (SetGetProcAddrFn)set_getprocaddress_fn;
    SetMainFbSizeFn set_fb = (SetMainFbSizeFn)set_getmainfbsize_fn;
    if (set_gpa == NULL) {
        set_gpa = (SetGetProcAddrFn)dlsym(RTLD_DEFAULT, "set_getprocaddress");
    }
    if (set_fb == NULL) {
        set_fb = (SetMainFbSizeFn)dlsym(RTLD_DEFAULT, "set_getmainfbsize");
    }
    if (set_gpa == NULL && set_fb == NULL) {
        return;
    }
    if (g_gl4es_wired) {
        return;
    }
    if (set_gpa != NULL) {
        set_gpa(oc_egl_get_proc_address);
        __android_log_print(ANDROID_LOG_INFO, TAG, "wired gl4es set_getprocaddress");
    }
    if (set_fb != NULL) {
        set_fb(oc_get_main_fb_size);
        __android_log_print(ANDROID_LOG_INFO, TAG, "wired gl4es set_getmainfbsize");
    }
    g_gl4es_wired = 1;
}

static int choose_egl_config(EGLDisplay dpy, EGLConfig *out_cfg) {
    static const EGLint attrs_24[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT | EGL_PBUFFER_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8,
        EGL_DEPTH_SIZE, 24,
        EGL_STENCIL_SIZE, 8,
        EGL_NONE,
    };
    static const EGLint attrs_16[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT | EGL_PBUFFER_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8,
        EGL_DEPTH_SIZE, 16,
        EGL_NONE,
    };
    static const EGLint attrs_min[] = {
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_NONE,
    };
    const EGLint *candidates[] = {attrs_24, attrs_16, attrs_min};
    for (size_t i = 0; i < 3; i++) {
        EGLint count = 0;
        if (eglChooseConfig(dpy, candidates[i], out_cfg, 1, &count) && count > 0) {
            return 1;
        }
    }
    return 0;
}

static EGLSurface create_pbuffer_surface(EGLDisplay dpy, EGLConfig cfg, int w, int h) {
    EGLint pbuf_attrs[] = {
        EGL_WIDTH, w > 0 ? w : 1,
        EGL_HEIGHT, h > 0 ? h : 1,
        EGL_NONE,
    };
    return eglCreatePbufferSurface(dpy, cfg, pbuf_attrs);
}

int opencore_egl_init(void) {
    pthread_mutex_lock(&g_egl_lock);
    if (g_egl_initialized && g_display != EGL_NO_DISPLAY && g_config != NULL) {
        pthread_mutex_unlock(&g_egl_lock);
        return 1;
    }

    EGLDisplay dpy = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    if (dpy == EGL_NO_DISPLAY) {
        __android_log_print(ANDROID_LOG_ERROR, TAG, "eglGetDisplay failed");
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }
    EGLint major = 0;
    EGLint minor = 0;
    if (!eglInitialize(dpy, &major, &minor)) {
        __android_log_print(ANDROID_LOG_ERROR, TAG, "eglInitialize failed: 0x%x", eglGetError());
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }
    EGLConfig cfg = NULL;
    if (!choose_egl_config(dpy, &cfg)) {
        __android_log_print(ANDROID_LOG_ERROR, TAG, "eglChooseConfig failed: 0x%x", eglGetError());
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }
    g_display = dpy;
    g_config = cfg;
    g_egl_initialized = 1;
    __android_log_print(ANDROID_LOG_INFO, TAG, "EGL %d.%d initialized", major, minor);
    pthread_mutex_unlock(&g_egl_lock);

    opencore_egl_init_gl4es(NULL, NULL);
    return 1;
}

static int bind_window_surface(OcEglContext *ctx) {
    if (ctx == NULL || !ctx->is_main || g_display == EGL_NO_DISPLAY || g_config == NULL) {
        return 0;
    }
    unsigned long long gen = 0;
    int w = 0;
    int h = 0;
    ANativeWindow *win = (ANativeWindow *)opencore_surface_acquire(&gen, &w, &h);
    if (win == NULL) {
        frame_stats_reset(ctx);
        if (ctx->surface == EGL_NO_SURFACE) {
            ctx->surface = create_pbuffer_surface(g_display, g_config, 1280, 720);
            ctx->is_pbuffer = 1;
            ctx->bound_gen = gen;
        }
        return 0;
    }
    if (ctx->surface != EGL_NO_SURFACE && !ctx->is_pbuffer && ctx->bound_gen == gen) {
        opencore_surface_release(win);
        return 1;
    }

    frame_stats_reset(ctx);
    if (ctx->surface != EGL_NO_SURFACE) {
        if (t_current_ctx == ctx) {
            eglMakeCurrent(g_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        }
        eglDestroySurface(g_display, ctx->surface);
        ctx->surface = EGL_NO_SURFACE;
    }
    if (ctx->bound_window != NULL) {
        opencore_surface_release(ctx->bound_window);
        ctx->bound_window = NULL;
    }

    EGLint format = 0;
    eglGetConfigAttrib(g_display, g_config, EGL_NATIVE_VISUAL_ID, &format);
    ANativeWindow_setBuffersGeometry(win, w > 0 ? w : 0, h > 0 ? h : 0, format);
    EGLSurface surf = eglCreateWindowSurface(g_display, g_config, win, NULL);
    if (surf == EGL_NO_SURFACE) {
        __android_log_print(
            ANDROID_LOG_WARN, TAG, "eglCreateWindowSurface failed (0x%x), falling back to pbuffer",
            eglGetError());
        opencore_surface_release(win);
        ctx->surface = create_pbuffer_surface(g_display, g_config, w > 0 ? w : 1280, h > 0 ? h : 720);
        ctx->is_pbuffer = 1;
        ctx->bound_gen = gen;
        return ctx->surface != EGL_NO_SURFACE;
    }
    ctx->surface = surf;
    ctx->bound_window = win;
    ctx->bound_gen = gen;
    ctx->is_pbuffer = 0;
    __android_log_print(
        ANDROID_LOG_INFO, TAG,
        "bound EGLWindowSurface (%dx%d buffer, scale %.2f)",
        w, h, opencore_surface_render_scale());
    return 1;
}

void *opencore_egl_create_context(void *share_ctx) {
    if (!opencore_egl_init()) {
        return NULL;
    }

    /* Wait briefly for Compose SurfaceView to attach on cold launch. */
    if (share_ctx == NULL) {
        opencore_surface_wait(3000);
    }

    EGLContext share = share_ctx != NULL ? ((OcEglContext *)share_ctx)->context : EGL_NO_CONTEXT;
    /* Always prefer GLES 3 (backwards-compatible with GLES 2 and required for
     * GLSL 300/310 es shaders & glBlitFramebuffer in MC 1.20.1+). */
    int versions[2] = {3, 2};

    EGLContext egl_ctx = EGL_NO_CONTEXT;
    for (int i = 0; i < 2 && egl_ctx == EGL_NO_CONTEXT; i++) {
        EGLint ctx_attrs[] = {EGL_CONTEXT_CLIENT_VERSION, versions[i], EGL_NONE};
        egl_ctx = eglCreateContext(g_display, g_config, share, ctx_attrs);
        if (egl_ctx != EGL_NO_CONTEXT) {
            __android_log_print(ANDROID_LOG_INFO, TAG, "created EGLContext (GLES %d)", versions[i]);
        }
    }
    if (egl_ctx == EGL_NO_CONTEXT) {
        __android_log_print(ANDROID_LOG_ERROR, TAG, "eglCreateContext failed: 0x%x", eglGetError());
        return NULL;
    }

    OcEglContext *ctx = (OcEglContext *)calloc(1, sizeof(OcEglContext));
    if (ctx == NULL) {
        eglDestroyContext(g_display, egl_ctx);
        return NULL;
    }
    ctx->context = egl_ctx;
    ctx->surface = EGL_NO_SURFACE;
    ctx->is_main = (share_ctx == NULL) ? 1 : 0;

    if (ctx->is_main) {
        frame_stats_init_context(ctx);
        bind_window_surface(ctx);
    } else {
        ctx->surface = create_pbuffer_surface(g_display, g_config, 1, 1);
        ctx->is_pbuffer = 1;
    }
    return ctx;
}

void *opencore_egl_get_current_context(void) { return t_current_ctx; }

/* EGL associates the interval with the draw surface. A replacement window
 * starts at the driver default even when the GL context is reused. */
static void restore_swap_interval(OcEglContext *ctx) {
    if (ctx->interval_set && !ctx->is_pbuffer &&
        !eglSwapInterval(g_display, ctx->swap_interval)) {
        __android_log_print(ANDROID_LOG_WARN, TAG, "swap interval restore failed: 0x%x", eglGetError());
        ctx->interval_set = 0;
        frame_stats_reset(ctx);
    }
}

void opencore_egl_make_current(void *handle) {
    if (g_display == EGL_NO_DISPLAY) {
        return;
    }
    if (handle == NULL) {
        frame_stats_reset(t_current_ctx);
        eglMakeCurrent(g_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        t_current_ctx = NULL;
        return;
    }
    OcEglContext *ctx = (OcEglContext *)handle;
    if (ctx->is_main) {
        bind_window_surface(ctx);
    }
    if (t_current_ctx != ctx) {
        frame_stats_reset(t_current_ctx);
        frame_stats_reset(ctx);
    } else if (ctx->stats_epoch != 0 && (eglGetCurrentContext() != ctx->context ||
                   eglGetCurrentSurface(EGL_DRAW) != ctx->surface)) {
        frame_stats_reset(ctx);
    }
    if (!eglMakeCurrent(g_display, ctx->surface, ctx->surface, ctx->context)) {
        frame_stats_reset(t_current_ctx);
        frame_stats_reset(ctx);
        __android_log_print(ANDROID_LOG_WARN, TAG, "eglMakeCurrent failed: 0x%x", eglGetError());
        return;
    }
    t_current_ctx = ctx;
    restore_swap_interval(ctx);
}

static unsigned long g_swap_count = 0;
/* Called by ART from the same render thread via the game exchange. Without
 * a matching current context there is no sample. No cross-thread GL calls. */
JNIEXPORT jintArray JNICALL
Java_io_opencore_openbridge_GameControl_nativeFrameWindow(JNIEnv *env, jclass cls, jboolean enable) {
    (void)cls;
    OcEglContext *ctx = t_current_ctx;
    if (!ctx || !ctx->is_main || g_display == EGL_NO_DISPLAY ||
            eglGetCurrentContext() != ctx->context) return NULL;
    OcFrameLoad *load = &ctx->load;
    if (!enable || ctx->is_pbuffer) {
        frame_load_discard(load);
        return NULL;
    }
    if (!load->fences) {
        EGLint version = 0;
        load->fences = eglQueryContext(g_display, ctx->context,
                EGL_CONTEXT_CLIENT_VERSION, &version) && version >= 3 ? 1 : -1;
    }
    int64_t now = monotonic_ns(), cpu = render_cpu_ns();
    int64_t span = now - load->wall_start;
    jintArray out = NULL;
    if (load->wall_start && load->cpu_start && cpu >= load->cpu_start &&
            span >= 100000000LL && span <= 2000000000LL && load->submitted > 0) {
        jint samples = 0, pending = 0;
        for (int i = 0; i < 12; ++i) {
            if (load->completed[i] > 0 && now - load->completed[i] <= 1500000000LL) {
                ++samples;
                pending += load->missed[i];
            }
        }
        jint values[] = {
            frame_load_ratio(cpu - load->cpu_start, span),
            frame_load_ratio(load->swap_ns, span),
            (jint)load->submitted, samples, pending, (jint)(load->probe_ns / 1000)
        };
        out = (*env)->NewIntArray(env, 6);
        if (out) (*env)->SetIntArrayRegion(env, out, 0, 6, values);
    }
    load->wall_start = now;
    load->cpu_start = cpu;
    load->swap_ns = 0;
    load->submitted = 0;
    load->probe_ns = 0;
    return out;
}

static atomic_llong g_submitted_frames;

JNIEXPORT jlong JNICALL Java_io_opencore_core_Native_nativeSubmittedFrames(JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    return (jlong)atomic_load_explicit(&g_submitted_frames, memory_order_relaxed);
}

void opencore_egl_swap_buffers(void *handle) {
    if (g_display == EGL_NO_DISPLAY || handle == NULL) {
        return;
    }
    OcEglContext *ctx = (OcEglContext *)handle;
    if (ctx->is_main) {
        /* Wake immediately on attach, but keep the background wait bounded
         * so the game can process quit requests while the surface is absent. */
        unsigned long long gen = opencore_surface_wait(100);
        if (gen == 0) {
            frame_stats_reset(ctx);
            return;
        }
        if (ctx->bound_gen != gen || ctx->is_pbuffer || ctx->surface == EGL_NO_SURFACE) {
            if (!bind_window_surface(ctx)) return;
            if (t_current_ctx == ctx &&
                !eglMakeCurrent(g_display, ctx->surface, ctx->surface, ctx->context)) {
                ctx->bound_gen = 0; /* Retry on the next swap. */
                __android_log_print(ANDROID_LOG_WARN, TAG, "rebind failed: 0x%x", eglGetError());
                return;
            }
            if (t_current_ctx == ctx) restore_swap_interval(ctx);
        }
    }
    if (ctx->surface != EGL_NO_SURFACE) {
        g_swap_count++;
        if (g_swap_count == 1 || g_swap_count == 60) {
            EGLint sw = 0, sh = 0;
            eglQuerySurface(g_display, ctx->surface, EGL_WIDTH, &sw);
            eglQuerySurface(g_display, ctx->surface, EGL_HEIGHT, &sh);
            GLint vp[4] = {0, 0, 0, 0};
            glGetIntegerv(GL_VIEWPORT, vp);
            const char *vend = (const char *)glGetString(GL_VENDOR);
            const char *rend = (const char *)glGetString(GL_RENDERER);
            const char *ver = (const char *)glGetString(GL_VERSION);
            __android_log_print(
                ANDROID_LOG_INFO, TAG,
                "swap#%lu surf=%dx%d vp=(%d,%d,%d,%d) gl=[%s|%s|%s]",
                g_swap_count, sw, sh, vp[0], vp[1], vp[2], vp[3],
                vend ? vend : "?", rend ? rend : "?", ver ? ver : "?");
        }
        int64_t swap_start = 0;
        if (ctx == t_current_ctx && ctx->load.wall_start && !ctx->is_pbuffer) {
            swap_start = frame_load_probe(&ctx->load, monotonic_ns());
        }
        if (!eglSwapBuffers(g_display, ctx->surface)) {
            frame_stats_reset(ctx);
            EGLint err = eglGetError();
            if (err == EGL_BAD_SURFACE || err == EGL_BAD_NATIVE_WINDOW) {
                ctx->bound_gen = 0;
            }
        } else if (ctx->is_main && !ctx->is_pbuffer) {
            /* One post-swap timestamp if either existing load telemetry or
             * opt-in submission stats needs it; none on the default path. */
            int64_t done = (swap_start || ctx->stats_epoch != 0) ? monotonic_ns() : 0;
            if (swap_start) {
                ctx->load.swap_ns += done - swap_start;
                ++ctx->load.submitted;
            }
            unsigned long long submitted_count = (unsigned long long)
                atomic_fetch_add_explicit(&g_submitted_frames, 1, memory_order_relaxed) + 1ULL;
            if (ctx->stats_epoch != 0) record_frame_stats(ctx, submitted_count, done);
        } else {
            frame_stats_reset(ctx);
        }
    } else {
        frame_stats_reset(ctx);
    }
}

int opencore_egl_swap_interval(int interval) {
    OcEglContext *ctx = t_current_ctx;
    if (!ctx || g_display == EGL_NO_DISPLAY || interval < 0) return 0;
    if (!eglSwapInterval(g_display, interval)) return 0;
    if (!ctx->interval_set || ctx->swap_interval != interval) frame_stats_reset(ctx);
    ctx->swap_interval = interval;
    ctx->interval_set = 1;
    return 1;
}

int opencore_egl_get_swap_interval(int *interval) {
    OcEglContext *ctx = t_current_ctx;
    if (!interval) return 0;
    *interval = 0;
    if (!ctx || g_display == EGL_NO_DISPLAY || ctx->is_pbuffer) return 0;
    EGLint min, max;
    if (!eglGetConfigAttrib(g_display, g_config, EGL_MIN_SWAP_INTERVAL, &min) ||
        !eglGetConfigAttrib(g_display, g_config, EGL_MAX_SWAP_INTERVAL, &max)) return 0;
    int value = ctx->interval_set ? ctx->swap_interval : 1;
    *interval = value < min ? min : value > max ? max : value;
    return 1;
}

void opencore_egl_set_window_hint(int hint, int value) {
    (void)hint;
    (void)value;
}

void opencore_egl_terminate(void) {
    pthread_mutex_lock(&g_egl_lock);
    frame_stats_clear_locked();
    if (++g_frame_stats_epoch == 0) g_frame_stats_epoch = 1;
    if (g_display != EGL_NO_DISPLAY) {
        if (t_current_ctx && eglGetCurrentContext() == t_current_ctx->context)
            frame_load_discard(&t_current_ctx->load);
        eglMakeCurrent(g_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        eglTerminate(g_display);
        g_display = EGL_NO_DISPLAY;
    }
    g_config = NULL;
    g_egl_initialized = 0;
    t_current_ctx = NULL;
    pthread_mutex_unlock(&g_egl_lock);
}

void opencore_glfw_start_pumping(void) {}

void opencore_glfw_stop_pumping(void) {}

void opencore_glfw_set_showing_window(long long window) {
    pthread_mutex_lock(&g_input_cb_lock);
    g_showing_window = window;
    pthread_mutex_unlock(&g_input_cb_lock);
}

long long opencore_glfw_set_callback(int kind, long long fn_ptr) {
    pthread_mutex_lock(&g_input_cb_lock);
    switch (kind) {
        case OC_CB_CHAR:
            g_char_cb = (GlfwCharCb)(uintptr_t)fn_ptr;
            break;
        case OC_CB_CHAR_MODS:
            g_char_mods_cb = (GlfwCharModsCb)(uintptr_t)fn_ptr;
            break;
        case OC_CB_CURSOR_ENTER:
            g_cursor_enter_cb = (GlfwCursorEnterCb)(uintptr_t)fn_ptr;
            break;
        case OC_CB_CURSOR_POS:
            g_cursor_pos_cb = (GlfwCursorPosCb)(uintptr_t)fn_ptr;
            break;
        case OC_CB_KEY:
            g_key_cb = (GlfwKeyCb)(uintptr_t)fn_ptr;
            break;
        case OC_CB_MOUSE_BUTTON:
            g_mouse_btn_cb = (GlfwMouseBtnCb)(uintptr_t)fn_ptr;
            break;
        case OC_CB_SCROLL:
            g_scroll_cb = (GlfwScrollCb)(uintptr_t)fn_ptr;
            break;
        default:
            break;
    }
    pthread_mutex_unlock(&g_input_cb_lock);
    /* Android LWJGL GLFW stores the returned address in mGLFW*Callback to keep
     * the libffi callback closure strongly referenced across GC cycles. */
    return fn_ptr;
}

void opencore_glfw_get_cursor(double *x, double *y) {
    pthread_mutex_lock(&g_input_cb_lock);
    if (x != NULL) *x = g_cursor_x;
    if (y != NULL) *y = g_cursor_y;
    pthread_mutex_unlock(&g_input_cb_lock);
}

void opencore_glfw_set_cursor(double x, double y) {
    pthread_mutex_lock(&g_input_cb_lock);
    g_cursor_x = x;
    g_cursor_y = y;
    pthread_mutex_unlock(&g_input_cb_lock);
}

int opencore_glfw_set_input_ready(int ready) {
    pthread_mutex_lock(&g_input_cb_lock);
    g_input_ready = ready ? 1 : 0;
    int result = g_input_ready;
    pthread_mutex_unlock(&g_input_cb_lock);
    return result;
}

void opencore_glfw_set_grabbing(int grabbing) {
    pthread_mutex_lock(&g_input_cb_lock);
    atomic_store_explicit(&g_grabbing, grabbing ? 1 : 0, memory_order_release);
    pthread_mutex_unlock(&g_input_cb_lock);
    __android_log_print(ANDROID_LOG_DEBUG, TAG, "pointer grab=%d",
                        atomic_load_explicit(&g_grabbing, memory_order_relaxed));
}

JNIEXPORT jboolean JNICALL Java_io_opencore_core_Native_nativeIsPointerGrabbed(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    int grabbed = atomic_load_explicit(&g_grabbing, memory_order_acquire);
    return grabbed ? JNI_TRUE : JNI_FALSE;
}

int opencore_glfw_move_cursor(float dx, float dy, double *x, double *y) {
    pthread_mutex_lock(&g_input_cb_lock);
    int grabbed = atomic_load_explicit(&g_grabbing, memory_order_relaxed);
    if (grabbed) {
        *x = (g_cursor_x += dx);
        *y = (g_cursor_y += dy);
    }
    pthread_mutex_unlock(&g_input_cb_lock);
    return grabbed;
}

void opencore_glfw_pump_events(long long window) {
    OcInputEvent batch[64];
    int n = opencore_input_drain(batch, 64);
    if (n <= 0) {
        return;
    }

    pthread_mutex_lock(&g_input_cb_lock);
    long long target = window != 0 ? window : g_showing_window;
    GlfwCursorPosCb pos_cb = g_cursor_pos_cb;
    GlfwMouseBtnCb btn_cb = g_mouse_btn_cb;
    GlfwKeyCb key_cb = g_key_cb;
    GlfwCharCb char_cb = g_char_cb;
    GlfwCharModsCb char_mods_cb = g_char_mods_cb;
    int ready = g_input_ready;
    pthread_mutex_unlock(&g_input_cb_lock);

    if (!ready || target == 0) {
        return;
    }

    for (int i = 0; i < n; i++) {
        const OcInputEvent *ev = &batch[i];
        if (ev->kind == OC_INPUT_LOOK) {
            double x, y;
            if (pos_cb && opencore_glfw_move_cursor(ev->x, ev->y, &x, &y)) pos_cb(target, x, y);
        } else if (ev->kind == 2) {
            float px = 0.0f;
            float py = 0.0f;
            opencore_surface_map_pointer(ev->x, ev->y, &px, &py);
            opencore_glfw_set_cursor((double)px, (double)py);
            if (pos_cb != NULL) {
                pos_cb(target, (double)px, (double)py);
            }
            if (btn_cb != NULL) {
                /* Android MotionEvent: 0=ACTION_DOWN -> GLFW_PRESS(1), 1/3=UP/CANCEL -> RELEASE(0) */
                if (ev->action == 0) {
                    btn_cb(target, 0, 1, 0);
                } else if (ev->action == 1 || ev->action == 3) {
                    btn_cb(target, 0, 0, 0);
                }
            }
        } else if (ev->kind == 1 && key_cb != NULL) {
            /* Android KeyEvent: 0=DOWN -> GLFW_PRESS(1), 1=UP -> RELEASE(0), 2=REPEAT(2) */
            int glfw_key = opencore_android_key_to_glfw(ev->code);
            int glfw_action = (ev->action == 0) ? 1 : ((ev->action == 2) ? 2 : 0);
            if (glfw_key >= 0) {
                key_cb(target, glfw_key, 0, glfw_action, 0);
            }
        } else if (ev->kind == 4 && btn_cb != NULL) {
            /* Direct mouse button (0=left, 1=right, ...): 0=down, 1=up. */
            int glfw_action = (ev->action == 0) ? 1 : 0;
            btn_cb(target, ev->code, glfw_action, 0);
        } else if (ev->kind == 3) {
            if (char_mods_cb != NULL) {
                char_mods_cb(target, (unsigned int)ev->code, 0);
            } else if (char_cb != NULL) {
                char_cb(target, (unsigned int)ev->code);
            }
        }
    }
}
