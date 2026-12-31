/* Linux host check: production size/scale/locking, Android window/log stand-ins.
 * Link with -Wl,--wrap=pthread_mutex_lock,--wrap=pthread_mutex_unlock to count
 * size-lock acquisitions and inject one resize at a deterministic legal instant. */
#include "opencore_bridge.h"
#include <android/native_window_jni.h>
#include <assert.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>

extern jboolean Java_io_opencore_core_Native_nativeAttachSurface(JNIEnv *, jobject, jobject, jint, jint);
extern void Java_io_opencore_core_Native_nativeDetachSurface(JNIEnv *, jobject);

static ANativeWindow window = { .refs = 1, .width = 1921, .height = 1081, .valid = true };
static void resize(int w, int h) {
    assert(Java_io_opencore_core_Native_nativeAttachSurface(NULL, NULL, (jobject)(void *)&window, w, h));
}
static void detach(void) { Java_io_opencore_core_Native_nativeDetachSurface(NULL, NULL); }

static _Thread_local int locks, resize_after_unlock;
extern int __real_pthread_mutex_lock(pthread_mutex_t *);
extern int __real_pthread_mutex_unlock(pthread_mutex_t *);
int __wrap_pthread_mutex_lock(pthread_mutex_t *mutex) {
    ++locks;
    return __real_pthread_mutex_lock(mutex);
}
int __wrap_pthread_mutex_unlock(pthread_mutex_t *mutex) {
    int rc = __real_pthread_mutex_unlock(mutex);
    if (!rc && resize_after_unlock) {
        resize_after_unlock = 0;
        resize(721, 1281);
    }
    return rc;
}

enum { CHANGES = 40000, READERS = 2 };
static atomic_int ready;
static atomic_bool done;

static void *read_sizes(void *unused) {
    (void)unused;
    atomic_fetch_add(&ready, 1);
    for (int i = 0; i < CHANGES || !atomic_load(&done); ++i) {
        int w, h;
        opencore_surface_size(&w, &h);
        assert((w == 0 && h == 0) || (w == 1441 && h == 811) || (w == 541 && h == 961));
    }
    return NULL;
}

int main(void) {
    assert(setenv("OPENCORE_RENDER_SCALE", "0.75", 1) == 0);
    int w, h;
    opencore_surface_size(&w, &h);
    assert(w == 0 && h == 0);
    resize(1921, 1081);
    locks = 0;
    w = opencore_surface_width();
    h = opencore_surface_height();
    assert(w == 1441 && h == 811 && locks == 2);
    locks = 0;
    opencore_surface_size(&w, &h);
    assert(w == 1441 && h == 811 && locks == 1);
    opencore_surface_size(&w, NULL);
    opencore_surface_size(NULL, &h);
    opencore_surface_size(NULL, NULL);
    assert(w == 1441 && h == 811 && atomic_load(&window.refs) == 2);

    /* Old legal sequence: reader unlocks after width, a resize publishes,
     * reader then observes height from the new configuration. */
    resize_after_unlock = 1;
    w = opencore_surface_width();
    h = opencore_surface_height();
    assert(w == 1441 && h == 961);
    resize(1921, 1081);
    resize_after_unlock = 1;
    opencore_surface_size(&w, &h);
    assert(w == 1441 && h == 811);
    opencore_surface_size(&w, &h);
    assert(w == 541 && h == 961);
    detach();

    pthread_t readers[READERS];
    for (int i = 0; i < READERS; ++i) assert(!pthread_create(&readers[i], NULL, read_sizes, NULL));
    while (atomic_load(&ready) != READERS) sched_yield();
    for (int i = 0; i < CHANGES; ++i) {
        if (i % 3 == 0) resize(1921, 1081);
        else if (i % 3 == 1) resize(721, 1281);
        else detach();
    }
    atomic_store(&done, true);
    for (int i = 0; i < READERS; ++i) assert(!pthread_join(readers[i], NULL));
    detach();
    assert(atomic_load(&window.refs) == 1);
    puts("logical size: legacy locks=2, pair locks=1; forced resize and concurrent snapshots passed");
    return 0;
}
