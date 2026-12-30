/* Real production surface_bridge.c on Linux, with only host-only window/log
 * stand-ins and monotonic pthread condition compatibility (no EGL/JVM). */
#include "opencore_bridge.h"
#include <android/native_window_jni.h>
#include <android/log.h>
#include <assert.h>
#include <inttypes.h>
#include <math.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

extern jboolean Java_io_opencore_core_Native_nativeAttachSurface(JNIEnv *, jobject, jobject, jint, jint);
extern void Java_io_opencore_core_Native_nativeDetachSurface(JNIEnv *, jobject);

static ANativeWindow a = { .refs = 1, .width = 1921, .height = 1081, .valid = true };
static ANativeWindow b = { .refs = 1, .width = 721, .height = 1281, .valid = true };
static ANativeWindow invalid = { .refs = 1, .width = 1, .height = 1, .valid = false };

static bool attach(ANativeWindow *window, int width, int height) {
    return Java_io_opencore_core_Native_nativeAttachSurface(NULL, NULL, (jobject)(void *)window, width, height) == JNI_TRUE;
}
static void detach(void) {
    Java_io_opencore_core_Native_nativeDetachSurface(NULL, NULL);
}
static unsigned long long inspect(ANativeWindow *expected, int width, int height) {
    unsigned long long generation = 0;
    int w = -1, h = -1;
    void *win = opencore_surface_acquire(&generation, &w, &h);
    assert(win == expected && w == width && h == height);
    opencore_surface_release(win);
    return generation;
}
static void mapped(float x, float y, float expected_x, float expected_y) {
    float out_x = -1, out_y = -1;
    opencore_surface_map_pointer(x, y, &out_x, &out_y);
    assert(fabsf(out_x - expected_x) < 0.001f && fabsf(out_y - expected_y) < 0.001f);
}
static uint64_t ns(void) {
    struct timespec time;
    assert(clock_gettime(CLOCK_MONOTONIC, &time) == 0);
    return (uint64_t)time.tv_sec * 1000000000 + (uint64_t)time.tv_nsec;
}

static void test_lifecycle(void) {
    assert(opencore_surface_wait(0) == 0 && opencore_surface_wait(-1) == 0);
    assert(opencore_surface_window() == NULL);
    assert(inspect(NULL, 0, 0) == 0);
    assert(opencore_surface_render_scale() == 0.75f);
    mapped(1921, 1081, 1921, 1081);
    assert(!attach(&invalid, 0, 0)); /* Failed attach preserves initial state. */
    assert(inspect(NULL, 0, 0) == 0 && atomic_load(&invalid.refs) == 1);
    unsigned before_wait = atomic_load(&oc_test_wait_calls);

    assert(attach(&a, 1920, 1080));
    unsigned long long gen = opencore_surface_wait(100);
    assert(gen == 1 && opencore_surface_wait(0) == gen && opencore_surface_wait(-5) == gen);
    assert(inspect(&a, 1440, 810) == gen);
    assert(opencore_surface_width() == 1440 && opencore_surface_height() == 810);
    assert(opencore_surface_window() == &a && atomic_load(&a.refs) == 2);
    mapped(1920, 1080, 1440, 810);
    assert(atomic_load(&oc_test_wait_calls) == before_wait); /* Stable ready path never blocks. */

    /* Retain one render-thread reference across same-window resize, rejected
     * replacement and later detach, while the producer releases its own. */
    unsigned long long held_gen;
    int held_w, held_h;
    void *held = opencore_surface_acquire(&held_gen, &held_w, &held_h);
    assert(held == &a && held_gen == gen && held_w == 1440 && held_h == 810);
    assert(atomic_load(&a.refs) == 3);
    assert(attach(&a, 1801, 1101));
    ++gen;
    assert(opencore_surface_wait(100) == gen && inspect(&a, 1351, 826) == gen);
    assert(atomic_load(&a.refs) == 3);
    mapped(1801, 1101, 1351, 826);
    assert(!attach(&invalid, 100, 100));
    assert(opencore_surface_wait(100) == gen && inspect(&a, 1351, 826) == gen);
    assert(atomic_load(&a.refs) == 3 && atomic_load(&invalid.refs) == 1);

    /* Replace window while retained A stays valid; use B's intrinsic size. */
    assert(attach(&b, -1, 0));
    ++gen;
    assert(opencore_surface_wait(100) == gen && inspect(&b, 541, 961) == gen);
    assert(atomic_load(&a.refs) == 2 && atomic_load(&b.refs) == 2);
    assert(ANativeWindow_getWidth(held) == a.width);
    opencore_surface_release(held);
    assert(atomic_load(&a.refs) == 1);

    held = opencore_surface_acquire(NULL, NULL, NULL);
    assert(held == &b && atomic_load(&b.refs) == 3);
    assert(!attach(NULL, 100, 100));
    ++gen;
    assert(opencore_surface_wait(0) == 0 && inspect(NULL, 0, 0) == gen);
    assert(atomic_load(&b.refs) == 2);
    /* Drop host/Java owner as well: only the acquired reference keeps B alive. */
    ANativeWindow_release(&b);
    assert(atomic_load(&b.refs) == 1 && ANativeWindow_getHeight(held) == b.height);
    opencore_surface_release(held);
    assert(atomic_load(&b.refs) == 0);
    /* Simulate a newly owned fake B for subsequent independent tests. */
    atomic_store(&b.refs, 1);

    assert(opencore_surface_wait(-1) == 0);
    assert(opencore_surface_window() == NULL && opencore_surface_width() == 0 && opencore_surface_height() == 0);
    mapped(50, -10, 50, -10);
    detach();
    ++gen;
    assert(inspect(NULL, 0, 0) == gen && opencore_surface_wait(0) == 0);
    opencore_surface_release(NULL);
}

static void *waiter(void *out) {
    unsigned long long *generation = out;
    *generation = opencore_surface_wait(1000);
    return NULL;
}

static void test_detached_timeout_and_wake(void) {
    unsigned previous_calls = atomic_load(&oc_test_wait_calls);
    uint64_t start = ns();
    assert(opencore_surface_wait(25) == 0);
    uint64_t elapsed = ns() - start;
    assert(elapsed >= 24000000 && elapsed < 5000000000ull);
    assert(atomic_load(&oc_test_wait_calls) > previous_calls);

    previous_calls = atomic_load(&oc_test_wait_calls);
    pthread_t thread;
    unsigned long long returned = 0;
    assert(pthread_create(&thread, NULL, waiter, &returned) == 0);
    /* Wrapper increments this while holding producer lock *before* entering
     * genuine cond wait. Attach then acquires the same lock after the wait
     * releases it, guaranteeing that we actually exercise the wake path. */
    start = ns();
    while (atomic_load_explicit(&oc_test_wait_calls, memory_order_acquire) == previous_calls) {
        assert(ns() - start < 5000000000ull);
        sched_yield();
    }
    assert(attach(&a, 1920, 1080));
    unsigned long long expected = opencore_surface_wait(100);
    assert(pthread_join(thread, NULL) == 0 && returned == expected && returned != 0);
    detach();
    assert(atomic_load(&a.refs) == 1);
}

enum { WRITES = 40000, READERS = 2 };
static _Atomic bool writer_done;
static _Atomic unsigned reads_ready;
static unsigned long long sequence_base;

static void *writer(void *unused) {
    (void)unused;
    while (atomic_load_explicit(&reads_ready, memory_order_acquire) != READERS) sched_yield();
    for (unsigned i = 0; i < WRITES; ++i) {
        switch (i % 4) {
            case 0: assert(attach(&a, 1920, 1080)); break;
            case 1: assert(!attach(NULL, 0, 0)); break;
            case 2: assert(attach(&b, 0, 0)); break;
            case 3: detach(); break;
        }
        if (i % 32 == 0) sched_yield();
    }
    atomic_store_explicit(&writer_done, true, memory_order_release);
    return NULL;
}

static unsigned phase(unsigned long long generation) {
    assert(generation > sequence_base && generation <= sequence_base + WRITES);
    return (unsigned)((generation - sequence_base - 1) % 4);
}

static void *reader(void *arg) {
    unsigned *observations = arg;
    unsigned long long previous_wait = 0, previous_acquire = sequence_base;
    atomic_fetch_add_explicit(&reads_ready, 1, memory_order_release);
    unsigned iterations = 0;
    do {
        unsigned long long ready = opencore_surface_wait(0);
        if (ready != 0) {
            assert(ready >= previous_wait && ready >= previous_acquire && phase(ready) % 2 == 0);
            previous_wait = ready;
            ++*observations;
        }
        unsigned long long acquired = 0;
        int w, h;
        void *win = opencore_surface_acquire(&acquired, &w, &h);
        assert(acquired >= previous_acquire);
        /* The scalar wait and subsequently locked acquire can legally see
         * different generations. Validate the snapshot on its own. */
        if (acquired == sequence_base) {
            assert(win == NULL && w == 0 && h == 0);
        } else {
            unsigned p = phase(acquired);
            if (p == 0) assert(win == &a && w == 1440 && h == 810);
            else if (p == 2) assert(win == &b && w == 541 && h == 961);
            else assert(win == NULL && w == 0 && h == 0);
        }
        if (win) assert(ANativeWindow_getWidth(win) > 0);
        opencore_surface_release(win);
        previous_acquire = acquired;
        ++iterations;
    } while (!atomic_load_explicit(&writer_done, memory_order_acquire) || iterations < 40000);
    return NULL;
}

static void test_concurrent_publication(void) {
    sequence_base = inspect(NULL, 0, 0);
    atomic_store(&writer_done, false);
    atomic_store(&reads_ready, 0);
    pthread_t writer_thread, readers[READERS];
    unsigned observed[READERS] = {0};
    for (unsigned i = 0; i < READERS; ++i)
        assert(pthread_create(&readers[i], NULL, reader, &observed[i]) == 0);
    assert(pthread_create(&writer_thread, NULL, writer, NULL) == 0);
    assert(pthread_join(writer_thread, NULL) == 0);
    for (unsigned i = 0; i < READERS; ++i) assert(pthread_join(readers[i], NULL) == 0);
    assert(observed[0] + observed[1] > 0);
    assert(inspect(NULL, 0, 0) == sequence_base + WRITES);
    assert(opencore_surface_wait(0) == 0 && atomic_load(&a.refs) == 1 && atomic_load(&b.refs) == 1);
}

enum { GROUPS = 15 };
static double bench_group(const char *mode, unsigned reps, unsigned long long *generation) {
    uint64_t started, elapsed;
    unsigned long long sum = 0, expected = 0;
    if (!strcmp(mode, "stable100") || !strcmp(mode, "stable0")) {
        int timeout = !strcmp(mode, "stable100") ? 100 : 0;
        expected = *generation * reps;
        started = ns();
        for (unsigned i = 0; i < reps; ++i) sum += opencore_surface_wait(timeout);
        elapsed = ns() - started;
    } else if (!strcmp(mode, "detached0")) {
        started = ns();
        for (unsigned i = 0; i < reps; ++i) sum += opencore_surface_wait(0);
        elapsed = ns() - started;
    } else if (!strcmp(mode, "acquire_release")) {
        expected = (*generation + 1440 + 810) * reps;
        started = ns();
        for (unsigned i = 0; i < reps; ++i) {
            unsigned long long gen;
            int w, h;
            void *win = opencore_surface_acquire(&gen, &w, &h);
            sum += gen + (unsigned)w + (unsigned)h;
            opencore_surface_release(win);
        }
        elapsed = ns() - started;
    } else if (!strcmp(mode, "reattach")) {
        /* Attach fake same-window object with alternating resize values;
         * real generation publication + wait, host fake window refcount only. */
        expected = *generation * reps + (unsigned long long)reps * (reps + 1) / 2;
        started = ns();
        for (unsigned i = 0; i < reps; ++i) {
            attach(&a, i % 2 ? 1920 : 1801, i % 2 ? 1080 : 1101);
            sum += opencore_surface_wait(100);
        }
        elapsed = ns() - started;
        *generation += reps;
    } else if (!strcmp(mode, "attach_detach")) {
        /* Actual bridge transitions; not real ANativeWindow/Android lifecycle latency. */
        expected = (*generation + 1) * reps + (unsigned long long)reps * (reps - 1);
        started = ns();
        for (unsigned i = 0; i < reps; ++i) {
            attach(i % 2 ? &a : &b, 0, 0);
            sum += opencore_surface_wait(100);
            detach();
            sum += opencore_surface_wait(0);
        }
        elapsed = ns() - started;
        *generation += (unsigned long long)reps * 2;
    } else {
        abort();
    }
    assert(sum == expected);
    return (double)elapsed / reps;
}

static void benchmark(const char *mode, unsigned reps) {
    assert(reps >= 1000 && reps <= 10000000);
    int attached = strcmp(mode, "detached0") != 0 && strcmp(mode, "attach_detach") != 0;
    if (attached) assert(attach(&a, 1920, 1080));
    unsigned long long gen = opencore_surface_wait(0);
    for (int g = -3; g < GROUPS; ++g) {
        double value = bench_group(mode, reps, &gen);
        if (g >= 0) printf("sample=%d ns_per_cycle=%.3f\n", g, value);
    }
    if (attached) {
        assert(opencore_surface_wait(100) == gen && atomic_load(&a.refs) == 2);
        detach();
    } else assert(opencore_surface_wait(0) == 0);
    assert(atomic_load(&a.refs) == 1 && atomic_load(&b.refs) == 1);
    printf("mode=%s groups=%d reps=%u errors=0\n", mode, GROUPS, reps);
}

int main(int argc, char **argv) {
    assert(setenv("OPENCORE_RENDER_SCALE", "0.75", 1) == 0);
    if (argc == 4 && !strcmp(argv[1], "bench")) {
        benchmark(argv[2], (unsigned)strtoul(argv[3], NULL, 10));
        return 0;
    }
    assert(argc == 1);
    test_lifecycle();
    test_detached_timeout_and_wake();
    test_concurrent_publication();
    /* Detached bounded sleep must actually have used the monotonic condition. */
    puts("surface_wait_host: lifecycle/null/failure/resize/refcount/map, timeout+wake, 40000 writer transitions + 2 readers OK");
    return 0;
}
