/* Host-only Android window/log and monotonic pthread condition stand-ins. */
#include <android/native_window_jni.h>
#include <android/log.h>
#include "pthread_compat.h"
#include <assert.h>

_Atomic unsigned oc_test_wait_calls;

void ANativeWindow_acquire(ANativeWindow *window) {
    assert(window && atomic_fetch_add_explicit(&window->refs, 1, memory_order_relaxed) > 0);
}
void ANativeWindow_release(ANativeWindow *window) {
    assert(window && atomic_fetch_sub_explicit(&window->refs, 1, memory_order_relaxed) > 0);
}
int32_t ANativeWindow_getWidth(ANativeWindow *window) {
    assert(window && atomic_load(&window->refs) > 0);
    return window->width;
}
int32_t ANativeWindow_getHeight(ANativeWindow *window) {
    assert(window && atomic_load(&window->refs) > 0);
    return window->height;
}
ANativeWindow *ANativeWindow_fromSurface(JNIEnv *env, jobject surface) {
    (void)env;
    ANativeWindow *window = (ANativeWindow *)(void *)surface;
    if (window && window->valid) {
        ANativeWindow_acquire(window);
        return window;
    }
    return NULL;
}
int __android_log_print(int priority, const char *tag, const char *format, ...) {
    (void)priority; (void)tag; (void)format;
    return 0;
}
int oc_test_cond_timedwait(pthread_cond_t *cond, pthread_mutex_t *lock, const struct timespec *deadline) {
    atomic_fetch_add_explicit(&oc_test_wait_calls, 1, memory_order_release);
    return pthread_cond_clockwait(cond, lock, CLOCK_MONOTONIC, deadline);
}
