/*
 * opencore clean-room input bridge (Apache-2.0).
 *
 * Lock-protected event queue plus JNI push/pop entry points so Android GLFW /
 * the game input thread can drain touch and key events.
 */
#include "opencore_bridge.h"
#include <pthread.h>

#define OC_INPUT_CAPACITY 256

static OcInputEvent g_events[OC_INPUT_CAPACITY];
static int g_head = 0;
static int g_tail = 0;
static int g_count = 0;
static pthread_mutex_t g_lock = PTHREAD_MUTEX_INITIALIZER;

static int push_event(OcInputEvent event) {
    pthread_mutex_lock(&g_lock);
    if (g_count < OC_INPUT_CAPACITY) {
        g_events[g_tail] = event;
        g_tail = (g_tail + 1) % OC_INPUT_CAPACITY;
        g_count++;
    }
    int count = g_count;
    pthread_mutex_unlock(&g_lock);
    return count;
}

int opencore_input_pop(OcInputEvent *out) {
    if (out == NULL) {
        return 0;
    }
    pthread_mutex_lock(&g_lock);
    if (g_count == 0) {
        pthread_mutex_unlock(&g_lock);
        return 0;
    }
    *out = g_events[g_head];
    g_head = (g_head + 1) % OC_INPUT_CAPACITY;
    g_count--;
    pthread_mutex_unlock(&g_lock);
    return 1;
}

int opencore_input_drain(OcInputEvent *out, int max_events) {
    int drained = 0;
    if (out == NULL || max_events <= 0) {
        return 0;
    }
    pthread_mutex_lock(&g_lock);
    while (g_count > 0 && drained < max_events) {
        out[drained++] = g_events[g_head];
        g_head = (g_head + 1) % OC_INPUT_CAPACITY;
        g_count--;
    }
    pthread_mutex_unlock(&g_lock);
    return drained;
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputKey(
    JNIEnv *env, jobject thiz, jint keycode, jint action) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {1, (int)keycode, (int)action, 0.0f, 0.0f};
    return push_event(event);
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputPointer(
    JNIEnv *env, jobject thiz, jfloat x, jfloat y, jint action) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {2, 0, (int)action, (float)x, (float)y};
    return push_event(event);
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativePendingInputCount(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    pthread_mutex_lock(&g_lock);
    int count = g_count;
    pthread_mutex_unlock(&g_lock);
    return count;
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativePollInput(
    JNIEnv *env, jobject thiz, jintArray out) {
    (void)thiz;
    if (out == NULL || (*env)->GetArrayLength(env, out) < 5) {
        return 0;
    }
    OcInputEvent event;
    if (!opencore_input_pop(&event)) {
        return 0;
    }
    jint values[5] = {
        (jint)event.kind,
        (jint)event.code,
        (jint)event.action,
        (jint)(event.x * 1000.0f),
        (jint)(event.y * 1000.0f),
    };
    (*env)->SetIntArrayRegion(env, out, 0, 5, values);
    return values[0];
}
