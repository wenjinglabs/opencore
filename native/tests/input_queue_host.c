/* Exercise actual JNI producers and the shared input queue (no JVM or EGL).
 * The optional bench times queue operations only, not a game/render loop. */
#define _POSIX_C_SOURCE 200809L
#include "opencore_bridge.h"
#include <assert.h>
#include <inttypes.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

extern jint Java_io_opencore_core_Native_nativeInputKey(JNIEnv *, jobject, jint, jint);
extern jint Java_io_opencore_core_Native_nativeInputPointer(JNIEnv *, jobject, jfloat, jfloat, jint);
extern jint Java_io_opencore_core_Native_nativeInputLook(JNIEnv *, jobject, jfloat, jfloat);
extern jint Java_io_opencore_core_Native_nativeInputMouseButton(JNIEnv *, jobject, jint, jint);
extern jint Java_io_opencore_core_Native_nativeInputChar(JNIEnv *, jobject, jint);
extern jint Java_io_opencore_core_Native_nativePendingInputCount(JNIEnv *, jobject);

/* Existing producer queue contract. Keep the test independent of private state. */
enum { CAPACITY = 2048, GROUPS = 15 };
static OcInputEvent out[CAPACITY];

static int pending(void) {
    return Java_io_opencore_core_Native_nativePendingInputCount(NULL, NULL);
}

static int key(int code, int action) {
    return Java_io_opencore_core_Native_nativeInputKey(NULL, NULL, code, action);
}

static int character(int code) {
    return Java_io_opencore_core_Native_nativeInputChar(NULL, NULL, code);
}

static int button(int code, int action) {
    return Java_io_opencore_core_Native_nativeInputMouseButton(NULL, NULL, code, action);
}

static int pointer(float x, float y, int action) {
    return Java_io_opencore_core_Native_nativeInputPointer(NULL, NULL, x, y, action);
}

static int look(float dx, float dy) {
    return Java_io_opencore_core_Native_nativeInputLook(NULL, NULL, dx, dy);
}

/* Alternating kinds preclude coalescing, but include release/repeat/cancel,
 * IME text, absolute coordinates and relative turns in FIFO checks. */
static OcInputEvent mixed_event(unsigned i) {
    switch (i % 5) {
        case 0: return (OcInputEvent){1, 29 + (int)(i % 26), (int)(i % 3), 0, 0};
        case 1: return (OcInputEvent){2, 0, (int)(i % 4), (float)(i % 4096) * 0.25f, -(float)(i % 2048)};
        case 2: return (OcInputEvent){3, 0x4e00 + (int)(i % 1024), 0, 0, 0};
        case 3: return (OcInputEvent){4, (int)(i % 3), (int)(i % 2), 0, 0};
        default: return (OcInputEvent){OC_INPUT_LOOK, 0, 2, (float)(i % 17) * 0.5f, -0.75f};
    }
}

static int enqueue(OcInputEvent event) {
    switch (event.kind) {
        case 1: return key(event.code, event.action);
        case 2: return pointer(event.x, event.y, event.action);
        case 3: return character(event.code);
        case 4: return button(event.code, event.action);
        case OC_INPUT_LOOK: return look(event.x, event.y);
        default: abort();
    }
}

static void same(OcInputEvent actual, OcInputEvent expect) {
    assert(actual.kind == expect.kind && actual.code == expect.code &&
           actual.action == expect.action && actual.x == expect.x && actual.y == expect.y);
}

static void fill_mixed(unsigned start, int count) {
    for (int i = 0; i < count; ++i) {
        enqueue(mixed_event(start + (unsigned)i));
    }
}

static void check_mixed(unsigned start, int count) {
    for (int i = 0; i < count; ++i) {
        same(out[i], mixed_event(start + (unsigned)i));
    }
}

static void advance(int count) {
    assert(count >= 0 && count <= CAPACITY);
    for (int i = 0; i < count; ++i) character(65 + i);
    assert(opencore_input_drain(out, count) == count);
}

static void test_empty_and_bounds(void) {
    OcInputEvent untouched = {9, 8, 7, 6, 5};
    out[0] = untouched;
    assert(opencore_input_drain(NULL, 10) == 0);
    assert(opencore_input_drain(out, 0) == 0);
    assert(opencore_input_drain(out, -1) == 0);
    assert(opencore_input_drain(out, INT32_MAX) == 0);
    assert(opencore_input_pop(NULL) == 0 && opencore_input_pop(out) == 0);
    same(out[0], untouched);
    assert(pending() == 0);
}

static void test_partial_full_and_wrap(void) {
    /* Initial head is zero; force a 64-event batch to straddle the ring end. */
    advance(CAPACITY - 19);
    fill_mixed(100, 64);
    assert(pending() == 64);
    OcInputEvent untouched = {9, 8, 7, 6, 5};
    out[17] = untouched;
    assert(opencore_input_drain(NULL, 64) == 0);
    assert(opencore_input_drain(out, -7) == 0);
    assert(pending() == 64);
    assert(opencore_input_drain(out, 17) == 17);
    check_mixed(100, 17);
    same(out[17], untouched);
    assert(opencore_input_drain(out, 33) == 33); /* spans wrap */
    check_mixed(117, 33);
    assert(opencore_input_pop(out) == 1);
    same(out[0], mixed_event(150));
    assert(opencore_input_drain(out, INT32_MAX) == 13);
    check_mixed(151, 13);
    assert(pending() == 0);

    /* Full queue keeps exactly the first CAPACITY nonmergeable events. */
    for (int i = 0; i < CAPACITY; ++i) {
        assert(character(1000 + i) == i + 1);
    }
    assert(key(29, 1) == CAPACITY);
    assert(pointer(100, 200, 1) == CAPACITY);
    assert(opencore_input_drain(out, INT32_MAX) == CAPACITY);
    for (int i = 0; i < CAPACITY; ++i) same(out[i], (OcInputEvent){3, 1000 + i, 0, 0, 0});
    assert(pending() == 0);
    /* Empty then re-fill at same wrapped head/tail. */
    fill_mixed(3, 128);
    assert(opencore_input_drain(out, 128) == 128);
    check_mixed(3, 128);
}

static void test_motion_boundaries(void) {
    assert(key(29, 0) == 1);
    for (int i = 0; i < 1024; ++i) look(1, -2);
    assert(pending() == 32); /* 30 single turns plus accumulated tail */
    assert(key(29, 1) == 33);
    assert(character(0x4e2d) == 34);
    assert(look(-2, 4) == 35);
    assert(button(1, 1) == 36);
    assert(opencore_input_drain(out, 64) == 36);
    same(out[0], (OcInputEvent){1, 29, 0, 0, 0});
    for (int i = 1; i <= 30; ++i) same(out[i], (OcInputEvent){OC_INPUT_LOOK, 0, 2, 1, -2});
    same(out[31], (OcInputEvent){OC_INPUT_LOOK, 0, 2, 994, -1988});
    same(out[32], (OcInputEvent){1, 29, 1, 0, 0});
    same(out[33], (OcInputEvent){3, 0x4e2d, 0, 0, 0});
    same(out[34], (OcInputEvent){OC_INPUT_LOOK, 0, 2, -2, 4});
    same(out[35], (OcInputEvent){4, 1, 1, 0, 0});

    assert(pointer(1, 2, 0) == 1);
    for (int i = 1; i <= 1024; ++i) pointer((float)i, -(float)i, 2);
    assert(pointer(1025, -1025, 1) == 33);
    assert(opencore_input_drain(out, 64) == 33);
    same(out[0], (OcInputEvent){2, 0, 0, 1, 2});
    for (int i = 1; i <= 30; ++i) same(out[i], (OcInputEvent){2, 0, 2, (float)i, -(float)i});
    same(out[31], (OcInputEvent){2, 0, 2, 1024, -1024});
    same(out[32], (OcInputEvent){2, 0, 1, 1025, -1025});
    assert(pending() == 0);
}

enum { THREAD_EVENTS = 100000, THREAD_WINDOW = 128 };
static _Atomic unsigned consumed;

static void *producer(void *unused) {
    (void)unused;
    for (unsigned i = 0; i < THREAD_EVENTS; ++i) {
        /* Keep below overflow capacity, allowing real producer/consumer overlap. */
        while (i - atomic_load_explicit(&consumed, memory_order_acquire) >= THREAD_WINDOW) sched_yield();
        character((int)i);
    }
    return NULL;
}

static void test_concurrent_fifo(void) {
    pthread_t thread;
    atomic_store(&consumed, 0);
    assert(pthread_create(&thread, NULL, producer, NULL) == 0);
    unsigned n = 0;
    while (n < THREAD_EVENTS) {
        int drained = opencore_input_drain(out, 1 + (int)(n % 64));
        if (drained == 0) sched_yield();
        for (int i = 0; i < drained; ++i) {
            same(out[i], (OcInputEvent){3, (int)n++, 0, 0, 0});
        }
        atomic_store_explicit(&consumed, n, memory_order_release);
    }
    assert(pthread_join(thread, NULL) == 0);
    assert(pending() == 0);
}

/* Distinct code ranges make per-producer order unambiguous without
 * assuming an interleaving schedule. Both remain below total queue capacity. */
static _Atomic unsigned consumed_by[2];

static void *multi_producer(void *arg) {
    unsigned id = *(const unsigned *)arg;
    for (unsigned i = 0; i < THREAD_EVENTS; ++i) {
        while (i - atomic_load_explicit(&consumed_by[id], memory_order_acquire) >= THREAD_WINDOW)
            sched_yield();
        character((int)(id * THREAD_EVENTS + i));
    }
    return NULL;
}

static void test_two_producers(void) {
    pthread_t threads[2];
    const unsigned ids[2] = {0, 1};
    unsigned seen[2] = {0, 0};
    for (unsigned i = 0; i < 2; ++i) {
        atomic_store(&consumed_by[i], 0);
        assert(pthread_create(&threads[i], NULL, multi_producer, (void *)&ids[i]) == 0);
    }
    while (seen[0] + seen[1] < 2 * THREAD_EVENTS) {
        int drained = opencore_input_drain(out, 1 + (int)((seen[0] + seen[1]) % 64));
        if (drained == 0) sched_yield();
        for (int i = 0; i < drained; ++i) {
            int code = out[i].code;
            assert(code >= 0 && code < 2 * THREAD_EVENTS);
            unsigned id = (unsigned)code / THREAD_EVENTS;
            same(out[i], (OcInputEvent){3, (int)(id * THREAD_EVENTS + seen[id]), 0, 0, 0});
            ++seen[id];
        }
        for (unsigned i = 0; i < 2; ++i)
            atomic_store_explicit(&consumed_by[i], seen[i], memory_order_release);
    }
    for (unsigned i = 0; i < 2; ++i) {
        assert(pthread_join(threads[i], NULL) == 0 && seen[i] == THREAD_EVENTS);
    }
    assert(pending() == 0);
}

static uint64_t ns(void) {
    struct timespec time;
    assert(clock_gettime(CLOCK_MONOTONIC, &time) == 0);
    return (uint64_t)time.tv_sec * 1000000000 + (uint64_t)time.tv_nsec;
}

/* Independent aggregate timing confirms tiny per-call measurements without
 * one clock pair per drain. Each nonempty iteration fills the real ring
 * before timing, drains exactly CAPACITY into disjoint output ranges, then
 * verifies all events. Empty loops time repeated empty calls only. */
static double bench_aggregate(int count, int reps, int roundtrip) {
    if (count == 0) {
        int total = 0;
        uint64_t begin = ns();
        for (int i = 0; i < reps; ++i) total += opencore_input_drain(out, 64);
        uint64_t elapsed = ns() - begin;
        assert(total == 0);
        return (double)elapsed / reps;
    }
    assert(CAPACITY % count == 0 && reps % (CAPACITY / count) == 0);
    uint64_t elapsed = 0;
    for (int r = 0; r < reps; r += CAPACITY / count) {
        unsigned start = (unsigned)r * 64;
        if (!roundtrip) fill_mixed(start, CAPACITY);
        int total = 0;
        uint64_t begin = ns();
        for (int offset = 0; offset < CAPACITY; offset += count) {
            if (roundtrip) fill_mixed(start + (unsigned)offset, count);
            total += opencore_input_drain(out + offset, count);
        }
        elapsed += ns() - begin;
        assert(total == CAPACITY);
        check_mixed(start, CAPACITY);
    }
    return (double)elapsed / reps;
}

static double bench_group(const char *mode, int count, int reps) {
    if (strcmp(mode, "aggregate") == 0) return bench_aggregate(count, reps, 0);
    if (strcmp(mode, "aggregate_roundtrip") == 0) return bench_aggregate(count, reps, 1);
    uint64_t elapsed = 0;
    const int e2e = strcmp(mode, "roundtrip") == 0;
    const int wrap = strcmp(mode, "wrap") == 0;
    for (int r = 0; r < reps; ++r) {
        unsigned start = (unsigned)r * 64;
        if (!e2e) fill_mixed(start, count);
        uint64_t begin = ns();
        if (e2e) fill_mixed(start, count);
        int n = opencore_input_drain(out, count ? count : 64);
        elapsed += ns() - begin;
        assert(n == count);
        check_mixed(start, n);
        /* Every wrap batch starts CAPACITY-19 positions into the array.
         * Preparation is excluded, so only the real two-segment drain is timed. */
        if (wrap) advance(CAPACITY - count);
    }
    return (double)elapsed / reps;
}

static void benchmark(const char *mode, int count, int reps) {
    assert(count >= 0 && count <= 64 && reps >= 128);
    assert(strcmp(mode, "drain") == 0 || strcmp(mode, "roundtrip") == 0 ||
           strcmp(mode, "aggregate") == 0 || (strcmp(mode, "aggregate_roundtrip") == 0 && count > 0) ||
           (strcmp(mode, "wrap") == 0 && count == 64));
    if (strcmp(mode, "wrap") == 0) advance(CAPACITY - 19);
    /* Independent timer pair cost, not subtracted from reported latency. */
    uint64_t timer = 0;
    for (int i = 0; i < 8192; ++i) {
        uint64_t a = ns();
        timer += ns() - a;
    }
    printf("timer_pair_ns=%.3f\n", (double)timer / 8192);
    for (int g = -3; g < GROUPS; ++g) {
        double value = bench_group(mode, count, reps);
        if (g >= 0) printf("sample=%d ns_per_batch=%.3f\n", g, value);
    }
    assert(pending() == 0);
    printf("mode=%s batch=%d groups=%d reps=%d errors=0\n", mode, count, GROUPS, reps);
}

int main(int argc, char **argv) {
    if (argc == 5 && strcmp(argv[1], "bench") == 0) {
        benchmark(argv[2], atoi(argv[3]), atoi(argv[4]));
        return 0;
    }
    assert(argc == 1);
    test_empty_and_bounds();
    test_partial_full_and_wrap();
    test_motion_boundaries();
    test_concurrent_fifo();
    test_two_producers();
    test_empty_and_bounds();
    puts("input_queue_host: empty/bounds, partial+wrap+full FIFO, motion boundaries, 100000 one-producer FIFO + 200000 two-producer FIFO events OK");
    return 0;
}
