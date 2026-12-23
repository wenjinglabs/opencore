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

#define TAG "opencore-surface"

static pthread_mutex_t g_surface_lock = PTHREAD_MUTEX_INITIALIZER;
static ANativeWindow *g_window = NULL;
static int g_width = 0;
static int g_height = 0;
static unsigned long long g_generation = 0;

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
    g_width = next_w;
    g_height = next_h;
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
    g_width = 0;
    g_height = 0;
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
    if (gen_out != NULL) *gen_out = g_generation;
    if (width_out != NULL) *width_out = g_width;
    if (height_out != NULL) *height_out = g_height;
    pthread_mutex_unlock(&g_surface_lock);
    return win;
}

void opencore_surface_release(void *window) {
    if (window != NULL) {
        ANativeWindow_release((ANativeWindow *)window);
    }
}

int opencore_surface_width(void) {
    pthread_mutex_lock(&g_surface_lock);
    int w = g_width;
    pthread_mutex_unlock(&g_surface_lock);
    return w;
}

int opencore_surface_height(void) {
    pthread_mutex_lock(&g_surface_lock);
    int h = g_height;
    pthread_mutex_unlock(&g_surface_lock);
    return h;
}
