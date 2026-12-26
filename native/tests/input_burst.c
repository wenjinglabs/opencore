/* Exercise the real JNI producer, input queue and SDL consumer without a JVM. */
#include "../opencore_bridge.h"
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern bool SDL_Init(uint32_t flags);
extern bool SDL_PollEvent(uint8_t *event);
extern void SDL_PumpEvents(void);
extern void SDL_Quit(void);
extern jint Java_io_opencore_core_Native_nativeInputKey(JNIEnv *, jobject, jint, jint);
extern jint Java_io_opencore_core_Native_nativeInputLook(JNIEnv *, jobject, jfloat, jfloat);
extern jint Java_io_opencore_core_Native_nativeInputPointer(JNIEnv *, jobject, jfloat, jfloat, jint);

static void key(int action) {
    Java_io_opencore_core_Native_nativeInputKey(NULL, NULL, 29, action);
}

static void pointer(int x, int action) {
    Java_io_opencore_core_Native_nativeInputPointer(NULL, NULL, (float)x, 40.0f, action);
}

static uint32_t next_event(void) {
    uint8_t event[128];
    if (!SDL_PollEvent(event)) return 0;
    uint32_t type;
    memcpy(&type, event, sizeof(type));
    return type;
}

int main(void) {
    if (!SDL_Init(0)) return 1;
    for (int i = 0; i < 240; ++i) key(i % 2);
    SDL_PumpEvents();
    SDL_PumpEvents();
    int keys = 0, up = 0, errors = 0;
    uint32_t type;
    while ((type = next_event()) != 0) {
        if (type != 0x300u + keys % 2) ++errors;
        if (type == 0x301) ++up;
        ++keys;
    }
    for (int i = 0; i < 160; ++i) pointer(i, i % 2);
    int events = 0, releases = 0;
    while ((type = next_event()) != 0) {
        static const uint32_t order[] = {0x400, 0x401, 0x400, 0x402};
        if (type != order[events % 4]) ++errors;
        if (type == 0x402) ++releases;
        ++events;
    }

    for (int i = 0; i < 32; ++i)
        Java_io_opencore_core_Native_nativeInputLook(NULL, NULL, 1.0f, -2.0f);
    key(0);
    key(1);
    if (next_event() != 0x300 || next_event() != 0x301 || next_event() != 0) ++errors;

    /* A producer burst must leave room for the release and preserve the net turn. */
    key(0);
    for (int i = 0; i < 1024; ++i)
        Java_io_opencore_core_Native_nativeInputLook(NULL, NULL, 1.0f, -2.0f);
    key(1);
    OcInputEvent batch[64];
    int n = opencore_input_drain(batch, 64);
    if (n < 3 || batch[0].kind != 1 || batch[0].action != 0 ||
        batch[n - 1].kind != 1 || batch[n - 1].action != 1) ++errors;
    float dx = 0, dy = 0;
    for (int i = 0; i < n; ++i) {
        if (batch[i].kind != OC_INPUT_LOOK) continue;
        dx += batch[i].x;
        dy += batch[i].y;
    }
    if (opencore_input_drain(batch, 64) != 0) ++errors;
    while (opencore_input_drain(batch, 64) != 0) {}
    pointer(0, 0);
    for (int i = 1; i <= 1024; ++i) pointer(i, 2);
    pointer(1025, 1);
    int m = opencore_input_drain(batch, 64);
    if (m < 3 || batch[0].action != 0 || batch[m - 2].x != 1024.0f ||
        batch[m - 1].action != 1 || batch[m - 1].x != 1025.0f) ++errors;
    printf("keys=%d/240 key_up=%d/120 touch_events=%d/320 touch_up=%d/80 "
           "turn=(%.0f,%.0f) look_queue=%d pointer_queue=%d errors=%d\n",
           keys, up, events, releases, dx, dy, n, m, errors);
    SDL_Quit();
    return keys == 240 && up == 120 && events == 320 && releases == 80 &&
           dx == 1024 && dy == -2048 && errors == 0 ? 0 : 2;
}
