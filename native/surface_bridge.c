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
#include <pthread.h>
#include <stdlib.h>

#define TAG "opencore-surface"

static pthread_mutex_t g_surface_lock = PTHREAD_MUTEX_INITIALIZER;
static ANativeWindow *g_window = NULL;
static int g_phys_width = 0;
static int g_phys_height = 0;
static unsigned long long g_generation = 0;
static float g_render_scale = -1.0f;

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
    pthread_mutex_unlock(&g_surface_lock);

    if (prev != NULL) {
        ANativeWindow_release(prev);
    }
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
