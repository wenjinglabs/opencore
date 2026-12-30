#ifndef OPENCORE_HOST_TEST_NATIVE_WINDOW_H
#define OPENCORE_HOST_TEST_NATIVE_WINDOW_H
/* Host-only stand-ins: exact reference ownership bookkeeping, not Android. */
#include <stdbool.h>
#include <stdatomic.h>
#include <stdint.h>

typedef struct ANativeWindow {
    atomic_int refs;
    int32_t width;
    int32_t height;
    bool valid;
} ANativeWindow;

void ANativeWindow_acquire(ANativeWindow *window);
void ANativeWindow_release(ANativeWindow *window);
int32_t ANativeWindow_getWidth(ANativeWindow *window);
int32_t ANativeWindow_getHeight(ANativeWindow *window);
#endif
