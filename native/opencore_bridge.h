/*
 * Shared declarations for the opencore clean-room native bridge (Apache-2.0).
 */
#ifndef OPENCORE_BRIDGE_H
#define OPENCORE_BRIDGE_H

#include <jni.h>

enum { OC_INPUT_LOOK = 5 };

typedef struct {
    int kind; /* 1 = key, 2 = pointer, 3 = char, 4 = button, 5 = camera delta */
    int code;
    int action;
    float x;
    float y;
} OcInputEvent;

enum {
    OC_CB_CHAR = 1,
    OC_CB_CHAR_MODS = 2,
    OC_CB_CURSOR_ENTER = 3,
    OC_CB_CURSOR_POS = 4,
    OC_CB_KEY = 5,
    OC_CB_MOUSE_BUTTON = 6,
    OC_CB_SCROLL = 7,
};

/* Forwards one log line to Kotlin `io.opencore.core.Native.onNativeLog`. */
void opencore_emit_log(const char *line);

/* Thread-safe surface handoff helpers for the render thread / EGL bridge. */
void *opencore_surface_window(void);
unsigned long long opencore_surface_wait(int timeout_ms);
void *opencore_surface_acquire(unsigned long long *gen_out, int *width_out, int *height_out);
void opencore_surface_release(void *window);
/* One coherent logical size; detached is (0, 0). Either output may be NULL. */
void opencore_surface_size(int *width, int *height);
#ifdef OPENCORE_EXPERIMENTAL_SURFACE_READY
/* Same-bridge JVM startup width predicate; not exported ABI. */
__attribute__((visibility("hidden"))) void opencore_surface_wait_size(int timeout_ms, int *width, int *height);
#endif
int opencore_surface_width(void);
int opencore_surface_height(void);
/* Millihertz preserves fractional Android modes for SDL. */
int opencore_surface_refresh_millihz(void);
/* Uniform EGL buffer scale in [0.5, 1.0] from OPENCORE_RENDER_SCALE. */
float opencore_surface_render_scale(void);
/* Maps physical SurfaceView pointer coordinates into scaled render coordinates. */
void opencore_surface_map_pointer(float x, float y, float *out_x, float *out_y);

/* Native input queue helpers (pop returns 1 when an event was copied). */
int opencore_input_pop(OcInputEvent *out);
int opencore_input_drain(OcInputEvent *out, int max_events);
/* Translates an Android KeyEvent keycode to a GLFW key constant (-1 unknown). */
int opencore_android_key_to_glfw(int keycode);

/* Clean-room EGL context & surface lifecycle (owned by game render thread). */
int opencore_egl_init(void);
void *opencore_egl_create_context(void *share_ctx);
void *opencore_egl_get_current_context(void);
void opencore_egl_make_current(void *ctx);
void opencore_egl_terminate(void);
void opencore_egl_set_window_hint(int hint, int value);
void opencore_egl_swap_buffers(void *ctx);
int opencore_egl_swap_interval(int interval);
int opencore_egl_get_swap_interval(int *interval);
void opencore_egl_init_gl4es(void *set_getprocaddress_fn, void *set_getmainfbsize_fn);

/* Clean-room GLFW callback & input pump bridge. */
void opencore_glfw_start_pumping(void);
void opencore_glfw_pump_events(long long window);
void opencore_glfw_stop_pumping(void);
void opencore_glfw_set_showing_window(long long window);
long long opencore_glfw_set_callback(int kind, long long fn_ptr);
void opencore_glfw_get_cursor(double *x, double *y);
void opencore_glfw_set_cursor(double x, double y);
int opencore_glfw_set_input_ready(int ready);
void opencore_glfw_set_grabbing(int grabbing);
int opencore_glfw_move_cursor(float dx, float dy, double *x, double *y);

#endif
