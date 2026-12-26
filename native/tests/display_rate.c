/* Exercise the packaged JNI, GLFW and SDL3 refresh-rate path on Android. */
#include <jni.h>
#include <stdbool.h>
#include <stdio.h>
#include <math.h>
#define GLFW_INCLUDE_NONE
#include "../third_party/glfw/glfw3.h"

typedef struct {
    int display_id, format, w, h;
    float pixel_density, refresh_rate;
    int numerator, denominator;
    void *internal;
} SdlMode;

extern void Java_io_opencore_core_Native_nativeDisplayRefreshRate(JNIEnv *, jobject, jfloat);
extern jlong Java_io_opencore_core_Native_nativeSubmittedFrames(JNIEnv *, jobject);
extern SdlMode *SDL_GetCurrentDisplayMode(int);
extern SdlMode *SDL_GetDesktopDisplayMode(int);
extern SdlMode **SDL_GetFullscreenDisplayModes(int, int *);
extern bool SDL_GetClosestFullscreenDisplayMode(int, int, int, float, bool, SdlMode *);
extern bool SDL_GL_GetSwapInterval(int *);

static int matches(const SdlMode *mode, float hz) {
    return mode && fabsf(mode->refresh_rate - hz) < 0.001f && mode->denominator > 0 &&
        fabsf((float)mode->numerator / mode->denominator - hz) < 0.001f;
}

static int check(float hz) {
    int count = 0;
    const int rounded = (int)(hz + 0.5f);
    if (glfwGetVideoMode(NULL)->refreshRate != rounded) return 1;
    if (glfwGetVideoModes(NULL, &count)->refreshRate != rounded || count != 1) return 2;
    SdlMode closest;
    if (!SDL_GetClosestFullscreenDisplayMode(1, 0, 0, 0, false, &closest) ||
        !matches(&closest, hz)) return 3;
    if (!matches(SDL_GetCurrentDisplayMode(1), hz)) return 4;
    if (!matches(SDL_GetDesktopDisplayMode(1), hz)) return 5;
    if (!matches(SDL_GetFullscreenDisplayModes(1, &count)[0], hz) || count != 1) return 6;
    return 0;
}

int main(void) {
    if (check(60.0f) || Java_io_opencore_core_Native_nativeSubmittedFrames(NULL, NULL) != 0) return 1;
    int interval = 42;
    if (SDL_GL_GetSwapInterval(&interval) || interval != 0) return 2;
    const float inputs[] = {120.0f, 144.0f, 119.88f, 240.00005f, 90.0f, NAN, -1.0f, INFINITY, 60.0f};
    const float expect[] = {120.0f, 144.0f, 119.88f, 240.0f, 90.0f, 90.0f, 90.0f, 90.0f, 60.0f};
    for (unsigned i = 0; i < sizeof(inputs) / sizeof(*inputs); i++) {
        Java_io_opencore_core_Native_nativeDisplayRefreshRate(NULL, NULL, inputs[i]);
        int error = check(expect[i]);
        if (error) {
            fprintf(stderr, "display_rate step=%u error=%d\n", i, error);
            return 10 + error;
        }
    }
    puts("display_rate glfw=ok sdl=ok changes=9 errors=0");
    return 0;
}
