/* Standalone on-device test. Link against the packaged SDL bridge. */
#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

extern bool SDL_Init(uint32_t flags);
extern uint64_t SDL_GetTicksNS(void);
extern uint64_t SDL_GetTicks(void);
extern void *SDL_CreateWindow(const char *title, int w, int h, uint64_t flags);
extern bool SDL_PollEvent(uint8_t *event);
extern void SDL_DestroyWindow(void *window);
extern void SDL_Quit(void);

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000u + (uint64_t)ts.tv_nsec;
}

int main(void) {
    const uint64_t started = now_ns();
    if (!SDL_Init(0)) return 1;
    uint64_t first = SDL_GetTicksNS();
    const struct timespec delay = {0, 12000000};
    nanosleep(&delay, NULL);
    if (!SDL_Init(0)) return 2;
    uint64_t before = SDL_GetTicksNS();
    uint64_t ms = SDL_GetTicks();
    uint64_t after = SDL_GetTicksNS();
    void *window = SDL_CreateWindow("clock", 320, 240, 0);
    uint8_t event[128];
    if (!window || !SDL_PollEvent(event)) return 3;
    uint64_t event_ns;
    memcpy(&event_ns, event + 8, sizeof(event_ns));
    uint64_t end = SDL_GetTicksNS();
    uint64_t elapsed = now_ns() - started;
    SDL_DestroyWindow(window);
    SDL_Quit();
    printf("first_ns=%" PRIu64 " ms=%" PRIu64 " event_ns=%" PRIu64
           " last_ns=%" PRIu64 " elapsed_ns=%" PRIu64 "\n",
           first, ms, event_ns, end, elapsed);
    if (first > elapsed || end > elapsed || before < first + 10000000) return 4;
    if (ms < before / 1000000 || ms > after / 1000000) return 5;
    if (event_ns < after || event_ns > end) return 6;
    return 0;
}
