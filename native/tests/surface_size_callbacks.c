/* Host ABI/lifecycle test with production GLFW, SDL and size logic. Only
 * Android window/log, empty input and EGL context/swap are stand-ins. */
#include "opencore_bridge.h"
#include <android/native_window_jni.h>
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#define GLFW_INCLUDE_NONE
#include "../third_party/glfw/glfw3.h"

extern jboolean Java_io_opencore_core_Native_nativeAttachSurface(JNIEnv *, jobject, jobject, jint, jint);
extern void Java_io_opencore_core_Native_nativeDetachSurface(JNIEnv *, jobject);
typedef struct SdlWindow SdlWindow;
extern SdlWindow *SDL_CreateWindow(const char *, int, int, uint64_t);
extern bool SDL_GetWindowSizeInPixels(SdlWindow *, int *, int *);
extern bool SDL_GL_SwapWindow(SdlWindow *);

static int fake_ctx, swaps, win_calls, fb_calls, expected_w, expected_h;
/* No controller/touch/keyboard work is injected into the size-only scenario. */
void oc_glfw_poll_pads(void) {}
int opencore_input_drain(OcInputEvent *out, int max) { (void)out; (void)max; return 0; }
int opencore_glfw_move_cursor(float dx, float dy, double *x, double *y) {
    (void)dx; (void)dy; (void)x; (void)y; abort();
}
void opencore_glfw_set_cursor(double x, double y) { (void)x; (void)y; abort(); }
int opencore_android_key_to_glfw(int key) { (void)key; abort(); }
void *opencore_egl_create_context(void *share) { (void)share; return &fake_ctx; }
void opencore_egl_make_current(void *ctx) { (void)ctx; }
void opencore_egl_swap_buffers(void *ctx) { assert(ctx == &fake_ctx); ++swaps; }

static void win_cb(GLFWwindow *window, int w, int h) {
    assert(window && w == expected_w && h == expected_h); ++win_calls;
}
static void fb_cb(GLFWwindow *window, int w, int h) {
    assert(window && w == expected_w && h == expected_h); ++fb_calls;
}

int main(void) {
    assert(!setenv("OPENCORE_RENDER_SCALE", "0.75", 1));
    ANativeWindow surface = { .refs = 1, .width = 1921, .height = 1081, .valid = true };
    assert(Java_io_opencore_core_Native_nativeAttachSurface(NULL, NULL, (jobject)(void *)&surface, 1921, 1081));
    GLFWwindow *win = glfwCreateWindow(800, 450, "test", NULL, NULL);
    assert(win);
    glfwSetWindowSizeCallback(win, win_cb);
    glfwSetFramebufferSizeCallback(win, fb_cb);
    expected_w = 1441; expected_h = 811;
    int w, h;
    glfwGetWindowSize(win, &w, &h);
    assert(w == expected_w && h == expected_h && win_calls == 0 && fb_calls == 0);
    glfwSwapBuffers(win);
    assert(win_calls == 1 && fb_calls == 1 && swaps == 1);

    assert(Java_io_opencore_core_Native_nativeAttachSurface(NULL, NULL, (jobject)(void *)&surface, 721, 1281));
    expected_w = 541; expected_h = 961;
    glfwGetFramebufferSize(win, &w, &h);
    assert(w == expected_w && h == expected_h && win_calls == 1 && fb_calls == 1);
    glfwPollEvents();
    assert(win_calls == 2 && fb_calls == 2 && swaps == 1);
    glfwSwapBuffers(win);
    glfwSwapBuffers(win);
    assert(win_calls == 2 && fb_calls == 2 && swaps == 3);
    SdlWindow *sdl = SDL_CreateWindow("test", 800, 450, 0);
    assert(sdl && SDL_GL_SwapWindow(sdl) && SDL_GL_SwapWindow(NULL));
    assert(SDL_GetWindowSizeInPixels(NULL, &w, &h) && w == 541 && h == 961);
    Java_io_opencore_core_Native_nativeDetachSurface(NULL, NULL);
    glfwSwapBuffers(win);
    assert(win_calls == 2 && fb_calls == 2 && swaps == 4);
    assert(SDL_GetWindowSizeInPixels(sdl, &w, &h) && w == 541 && h == 961);
    assert(SDL_GetWindowSizeInPixels(NULL, &w, &h) && w == 1280 && h == 720);
    glfwDestroyWindow(win);
    assert(atomic_load(&surface.refs) == 1);
    puts("GLFW pending/exactly-once resize callbacks, detached SDL/GLFW fallback and null window: OK");
    return 0;
}
