/*
 * opencore clean-room Android GLFW C API implementation (Apache-2.0).
 *
 * Exposes the standard GLFW 3.3/3.4 C ABI used by unmodified official LWJGL
 * jars. EGL context/surface, input queue and surface callbacks come from
 * libopencore_bridge.so; this file only implements the GLFW state machine.
 */
#define GLFW_INCLUDE_NONE
#define GLFW_INCLUDE_VULKAN
#include "third_party/glfw/glfw3.h"

#include "opencore_bridge.h"
#include <EGL/egl.h>
#include <android/log.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define TAG "opencore-glfw"

typedef struct OcGlfwWindow {
    void *egl_ctx;
    int width;
    int height;
    int notify_window_size;
    int notify_framebuffer_size;
    int should_close;
    int cursor_mode;
    int sticky_keys;
    int sticky_mouse_buttons;
    int resizable;
    int visible;
    int focused;
    int hovered;
    int iconified;
    int maximized;
    char *title;
    void *user_pointer;

    GLFWwindowposfun window_pos_cb;
    GLFWwindowsizefun window_size_cb;
    GLFWwindowclosefun window_close_cb;
    GLFWwindowrefreshfun window_refresh_cb;
    GLFWwindowfocusfun window_focus_cb;
    GLFWwindowiconifyfun window_iconify_cb;
    GLFWwindowmaximizefun window_maximize_cb;
    GLFWframebuffersizefun framebuffer_size_cb;
    GLFWwindowcontentscalefun window_content_scale_cb;
    GLFWkeyfun key_cb;
    GLFWcharfun char_cb;
    GLFWcharmodsfun char_mods_cb;
    GLFWmousebuttonfun mouse_button_cb;
    GLFWcursorposfun cursor_pos_cb;
    GLFWcursorenterfun cursor_enter_cb;
    GLFWscrollfun scroll_cb;
    GLFWdropfun drop_cb;
} OcGlfwWindow;

typedef struct {
    int width;
    int height;
} OcGlfwMonitor;

static OcGlfwMonitor g_monitor = {1280, 720};
static GLFWmonitor *g_monitor_ptr = (GLFWmonitor *)&g_monitor;
static GLFWmonitor *g_monitors[1] = {(GLFWmonitor *)&g_monitor};
static GLFWvidmode g_video_mode = {1280, 720, 8, 8, 8, 60};
static GLFWgammaramp g_gamma_ramp;

static OcGlfwWindow *g_main_window = NULL;
static OcGlfwWindow *g_current_context = NULL;
static int g_initialized = 0;
static int g_error_code = 0;
static const char *g_error_desc = "";
static GLFWerrorfun g_error_cb = NULL;
static GLFWmonitorfun g_monitor_cb = NULL;
static void *g_monitor_user_pointer = NULL;
static char *g_clipboard = NULL;
static struct timespec g_time_base;
static double g_time_offset = 0.0;
static unsigned char g_key_state[GLFW_KEY_LAST + 1];
static unsigned char g_mouse_state[GLFW_MOUSE_BUTTON_LAST + 1];

static void set_error(int code, const char *desc) {
    g_error_code = code;
    g_error_desc = desc != NULL ? desc : "";
    if (g_error_cb != NULL) {
        g_error_cb(code, g_error_desc);
    }
}

static void sync_time_base(void) {
    clock_gettime(CLOCK_MONOTONIC, &g_time_base);
    g_time_offset = 0.0;
}

static double now_seconds(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    double sec = (double)(ts.tv_sec - g_time_base.tv_sec) +
                 (double)(ts.tv_nsec - g_time_base.tv_nsec) / 1e9;
    return sec + g_time_offset;
}

static void update_video_mode(void) {
    int w = opencore_surface_width();
    int h = opencore_surface_height();
    if (w > 0) g_monitor.width = w;
    if (h > 0) g_monitor.height = h;
    g_video_mode.width = g_monitor.width;
    g_video_mode.height = g_monitor.height;
    g_video_mode.refreshRate = (opencore_surface_refresh_millihz() + 500) / 1000;
}

static void sync_window_size(OcGlfwWindow *win, int fire_callbacks) {
    if (win == NULL) return;
    int w = opencore_surface_width();
    int h = opencore_surface_height();
    if (w <= 0) w = win->width > 0 ? win->width : g_video_mode.width;
    if (h <= 0) h = win->height > 0 ? win->height : g_video_mode.height;
    /* Android chooses the actual surface size before LWJGL registers its
     * callbacks. A getter must not consume that pending resize, otherwise
     * the client maps input against its original requested window size. */
    if (w != win->width || h != win->height) {
        win->width = w;
        win->height = h;
        win->notify_window_size = 1;
        win->notify_framebuffer_size = 1;
    }
    if (!fire_callbacks) return;
    if (win->notify_window_size && win->window_size_cb != NULL) {
        win->notify_window_size = 0;
        win->window_size_cb((GLFWwindow *)win, w, h);
    }
    if (win->notify_framebuffer_size && win->framebuffer_size_cb != NULL) {
        win->notify_framebuffer_size = 0;
        win->framebuffer_size_cb((GLFWwindow *)win, w, h);
    }
}

int glfwInit(void) {
    memset(g_key_state, 0, sizeof(g_key_state));
    memset(g_mouse_state, 0, sizeof(g_mouse_state));
    g_initialized = 1;
    g_error_code = 0;
    g_error_desc = "";
    sync_time_base();
    update_video_mode();
    return GLFW_TRUE;
}

void glfwTerminate(void) {
    if (g_main_window != NULL) {
        glfwDestroyWindow((GLFWwindow *)g_main_window);
    }
    opencore_egl_terminate();
    free(g_clipboard);
    g_clipboard = NULL;
    g_initialized = 0;
    g_current_context = NULL;
}

void glfwInitHint(int hint, int value) { (void)hint; (void)value; }
void glfwInitAllocator(const GLFWallocator *allocator) { (void)allocator; }

void glfwGetVersion(int *major, int *minor, int *rev) {
    if (major != NULL) *major = 3;
    if (minor != NULL) *minor = 3;
    if (rev != NULL) *rev = 8;
}

const char *glfwGetVersionString(void) {
    return "3.3.8 opencore-android";
}

int glfwGetError(const char **description) {
    if (description != NULL) *description = g_error_desc;
    int code = g_error_code;
    g_error_code = 0;
    g_error_desc = "";
    return code;
}

GLFWerrorfun glfwSetErrorCallback(GLFWerrorfun callback) {
    GLFWerrorfun previous = g_error_cb;
    g_error_cb = callback;
    return previous;
}

int glfwGetPlatform(void) { return GLFW_PLATFORM_X11; }

int glfwPlatformSupported(int platform) {
    return (platform == GLFW_PLATFORM_X11 || platform == GLFW_PLATFORM_NULL) ? GLFW_TRUE : GLFW_FALSE;
}

GLFWmonitor **glfwGetMonitors(int *count) {
    if (count != NULL) *count = 1;
    return g_monitors;
}

GLFWmonitor *glfwGetPrimaryMonitor(void) { return g_monitor_ptr; }

void glfwGetMonitorPos(GLFWmonitor *monitor, int *xpos, int *ypos) {
    (void)monitor;
    if (xpos != NULL) *xpos = 0;
    if (ypos != NULL) *ypos = 0;
}

void glfwGetMonitorWorkarea(GLFWmonitor *monitor, int *xpos, int *ypos, int *width, int *height) {
    (void)monitor;
    update_video_mode();
    if (xpos != NULL) *xpos = 0;
    if (ypos != NULL) *ypos = 0;
    if (width != NULL) *width = g_video_mode.width;
    if (height != NULL) *height = g_video_mode.height;
}

void glfwGetMonitorPhysicalSize(GLFWmonitor *monitor, int *widthMM, int *heightMM) {
    (void)monitor;
    if (widthMM != NULL) *widthMM = 0;
    if (heightMM != NULL) *heightMM = 0;
}

void glfwGetMonitorContentScale(GLFWmonitor *monitor, float *xscale, float *yscale) {
    (void)monitor;
    if (xscale != NULL) *xscale = 1.0f;
    if (yscale != NULL) *yscale = 1.0f;
}

const char *glfwGetMonitorName(GLFWmonitor *monitor) {
    (void)monitor;
    return "Android display";
}

void glfwSetMonitorUserPointer(GLFWmonitor *monitor, void *pointer) {
    (void)monitor;
    g_monitor_user_pointer = pointer;
}

void *glfwGetMonitorUserPointer(GLFWmonitor *monitor) {
    (void)monitor;
    return g_monitor_user_pointer;
}

GLFWmonitorfun glfwSetMonitorCallback(GLFWmonitorfun callback) {
    GLFWmonitorfun previous = g_monitor_cb;
    g_monitor_cb = callback;
    return previous;
}

const GLFWvidmode *glfwGetVideoModes(GLFWmonitor *monitor, int *count) {
    (void)monitor;
    update_video_mode();
    if (count != NULL) *count = 1;
    return &g_video_mode;
}

const GLFWvidmode *glfwGetVideoMode(GLFWmonitor *monitor) {
    (void)monitor;
    update_video_mode();
    return &g_video_mode;
}

void glfwSetGamma(GLFWmonitor *monitor, float gamma) {
    (void)monitor;
    (void)gamma;
}

const GLFWgammaramp *glfwGetGammaRamp(GLFWmonitor *monitor) {
    (void)monitor;
    return &g_gamma_ramp;
}

void glfwSetGammaRamp(GLFWmonitor *monitor, const GLFWgammaramp *ramp) {
    (void)monitor;
    (void)ramp;
}

void glfwDefaultWindowHints(void) {}
void glfwWindowHint(int hint, int value) { (void)hint; (void)value; }
void glfwWindowHintString(int hint, const char *value) { (void)hint; (void)value; }

GLFWwindow *glfwCreateWindow(int width, int height, const char *title, GLFWmonitor *monitor, GLFWwindow *share) {
    (void)monitor;
    if (!g_initialized) glfwInit();
    OcGlfwWindow *win = (OcGlfwWindow *)calloc(1, sizeof(OcGlfwWindow));
    if (win == NULL) {
        set_error(GLFW_OUT_OF_MEMORY, "out of memory");
        return NULL;
    }
    win->title = title != NULL ? strdup(title) : strdup("");
    win->visible = GLFW_TRUE;
    win->focused = GLFW_TRUE;
    win->hovered = GLFW_TRUE;
    win->resizable = GLFW_FALSE;
    win->cursor_mode = GLFW_CURSOR_NORMAL;
    win->notify_window_size = 1;
    win->notify_framebuffer_size = 1;
    win->width = width > 0 ? width : 1280;
    win->height = height > 0 ? height : 720;
    void *share_ctx = share != NULL ? ((OcGlfwWindow *)share)->egl_ctx : NULL;
    win->egl_ctx = opencore_egl_create_context(share_ctx);
    if (win->egl_ctx == NULL) {
        free(win->title);
        free(win);
        set_error(GLFW_NO_WINDOW_CONTEXT, "failed to create EGL context");
        return NULL;
    }
    g_main_window = win;
    sync_window_size(win, 0);
    return (GLFWwindow *)win;
}

void glfwDestroyWindow(GLFWwindow *handle) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return;
    if (g_current_context == win) {
        opencore_egl_make_current(NULL);
        g_current_context = NULL;
    }
    if (g_main_window == win) {
        g_main_window = NULL;
    }
    free(win->title);
    free(win);
}

int glfwWindowShouldClose(GLFWwindow *handle) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    return win != NULL ? win->should_close : GLFW_FALSE;
}

void glfwSetWindowShouldClose(GLFWwindow *handle, int value) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win != NULL) win->should_close = value ? GLFW_TRUE : GLFW_FALSE;
}

const char *glfwGetWindowTitle(GLFWwindow *handle) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    return win != NULL && win->title != NULL ? win->title : "";
}

void glfwSetWindowTitle(GLFWwindow *handle, const char *title) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return;
    free(win->title);
    win->title = strdup(title != NULL ? title : "");
}

void glfwSetWindowIcon(GLFWwindow *handle, int count, const GLFWimage *images) {
    (void)handle; (void)count; (void)images;
}

void glfwGetWindowPos(GLFWwindow *handle, int *xpos, int *ypos) {
    (void)handle;
    if (xpos != NULL) *xpos = 0;
    if (ypos != NULL) *ypos = 0;
}

void glfwSetWindowPos(GLFWwindow *handle, int xpos, int ypos) {
    (void)handle; (void)xpos; (void)ypos;
}

void glfwGetWindowSize(GLFWwindow *handle, int *width, int *height) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    sync_window_size(win, 0);
    if (width != NULL) *width = win != NULL ? win->width : g_video_mode.width;
    if (height != NULL) *height = win != NULL ? win->height : g_video_mode.height;
}

void glfwSetWindowSizeLimits(GLFWwindow *handle, int minwidth, int minheight, int maxwidth, int maxheight) {
    (void)handle; (void)minwidth; (void)minheight; (void)maxwidth; (void)maxheight;
}

void glfwSetWindowAspectRatio(GLFWwindow *handle, int numer, int denom) {
    (void)handle; (void)numer; (void)denom;
}

void glfwSetWindowSize(GLFWwindow *handle, int width, int height) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return;
    win->width = width;
    win->height = height;
    if (win->window_size_cb != NULL) win->window_size_cb((GLFWwindow *)win, width, height);
    if (win->framebuffer_size_cb != NULL) win->framebuffer_size_cb((GLFWwindow *)win, width, height);
}

void glfwGetFramebufferSize(GLFWwindow *handle, int *width, int *height) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    sync_window_size(win, 0);
    if (width != NULL) *width = win != NULL ? win->width : g_video_mode.width;
    if (height != NULL) *height = win != NULL ? win->height : g_video_mode.height;
}

void glfwGetWindowFrameSize(GLFWwindow *handle, int *left, int *top, int *right, int *bottom) {
    (void)handle;
    if (left != NULL) *left = 0;
    if (top != NULL) *top = 0;
    if (right != NULL) *right = 0;
    if (bottom != NULL) *bottom = 0;
}

void glfwGetWindowContentScale(GLFWwindow *handle, float *xscale, float *yscale) {
    (void)handle;
    if (xscale != NULL) *xscale = 1.0f;
    if (yscale != NULL) *yscale = 1.0f;
}

float glfwGetWindowOpacity(GLFWwindow *handle) {
    (void)handle;
    return 1.0f;
}

void glfwSetWindowOpacity(GLFWwindow *handle, float opacity) {
    (void)handle; (void)opacity;
}

void glfwIconifyWindow(GLFWwindow *handle) { (void)handle; }
void glfwRestoreWindow(GLFWwindow *handle) { (void)handle; }
void glfwMaximizeWindow(GLFWwindow *handle) { (void)handle; }
void glfwShowWindow(GLFWwindow *handle) { (void)handle; }
void glfwHideWindow(GLFWwindow *handle) { (void)handle; }
void glfwFocusWindow(GLFWwindow *handle) { (void)handle; }
void glfwRequestWindowAttention(GLFWwindow *handle) { (void)handle; }
GLFWmonitor *glfwGetWindowMonitor(GLFWwindow *handle) { (void)handle; return NULL; }

void glfwSetWindowMonitor(GLFWwindow *handle, GLFWmonitor *monitor, int xpos, int ypos, int width, int height, int refreshRate) {
    (void)monitor; (void)xpos; (void)ypos; (void)refreshRate;
    if (handle != NULL && width > 0 && height > 0) glfwSetWindowSize(handle, width, height);
}

int glfwGetWindowAttrib(GLFWwindow *handle, int attrib) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return GLFW_FALSE;
    switch (attrib) {
        case GLFW_FOCUSED: return win->focused;
        case GLFW_VISIBLE: return win->visible;
        case GLFW_RESIZABLE: return win->resizable;
        case GLFW_HOVERED: return win->hovered;
        case GLFW_ICONIFIED: return win->iconified;
        case GLFW_MAXIMIZED: return win->maximized;
        case GLFW_FOCUS_ON_SHOW: return GLFW_TRUE;
        default: return GLFW_FALSE;
    }
}

void glfwSetWindowAttrib(GLFWwindow *handle, int attrib, int value) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return;
    switch (attrib) {
        case GLFW_RESIZABLE: win->resizable = value ? GLFW_TRUE : GLFW_FALSE; break;
        case GLFW_VISIBLE: win->visible = value ? GLFW_TRUE : GLFW_FALSE; break;
        case GLFW_FOCUSED: win->focused = value ? GLFW_TRUE : GLFW_FALSE; break;
        default: break;
    }
}

void glfwSetWindowUserPointer(GLFWwindow *handle, void *pointer) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win != NULL) win->user_pointer = pointer;
}

void *glfwGetWindowUserPointer(GLFWwindow *handle) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    return win != NULL ? win->user_pointer : NULL;
}

#define CB_SETTER(setter, field, type) \
type setter(GLFWwindow *handle, type callback) { \
    OcGlfwWindow *win = (OcGlfwWindow *)handle; \
    if (win == NULL) return NULL; \
    type previous = win->field; \
    win->field = callback; \
    return previous; \
}

CB_SETTER(glfwSetWindowPosCallback, window_pos_cb, GLFWwindowposfun)
CB_SETTER(glfwSetWindowSizeCallback, window_size_cb, GLFWwindowsizefun)
CB_SETTER(glfwSetWindowCloseCallback, window_close_cb, GLFWwindowclosefun)
CB_SETTER(glfwSetWindowRefreshCallback, window_refresh_cb, GLFWwindowrefreshfun)
CB_SETTER(glfwSetWindowFocusCallback, window_focus_cb, GLFWwindowfocusfun)
CB_SETTER(glfwSetWindowIconifyCallback, window_iconify_cb, GLFWwindowiconifyfun)
CB_SETTER(glfwSetWindowMaximizeCallback, window_maximize_cb, GLFWwindowmaximizefun)
CB_SETTER(glfwSetFramebufferSizeCallback, framebuffer_size_cb, GLFWframebuffersizefun)
CB_SETTER(glfwSetWindowContentScaleCallback, window_content_scale_cb, GLFWwindowcontentscalefun)
CB_SETTER(glfwSetKeyCallback, key_cb, GLFWkeyfun)
CB_SETTER(glfwSetCharCallback, char_cb, GLFWcharfun)
CB_SETTER(glfwSetCharModsCallback, char_mods_cb, GLFWcharmodsfun)
CB_SETTER(glfwSetMouseButtonCallback, mouse_button_cb, GLFWmousebuttonfun)
CB_SETTER(glfwSetCursorPosCallback, cursor_pos_cb, GLFWcursorposfun)
CB_SETTER(glfwSetCursorEnterCallback, cursor_enter_cb, GLFWcursorenterfun)
CB_SETTER(glfwSetScrollCallback, scroll_cb, GLFWscrollfun)
CB_SETTER(glfwSetDropCallback, drop_cb, GLFWdropfun)

#include "gamepads.h"

void glfwPollEvents(void) {
    oc_glfw_poll_pads();
    OcGlfwWindow *win = g_main_window;
    sync_window_size(win, 1);
    if (win == NULL) return;

    OcInputEvent batch[64];
    int n = opencore_input_drain(batch, 64);
    for (int i = 0; i < n; i++) {
        const OcInputEvent *ev = &batch[i];
        if (ev->kind == OC_INPUT_LOOK) {
            double x, y;
            if (opencore_glfw_move_cursor(ev->x, ev->y, &x, &y) && win->cursor_pos_cb) {
                win->cursor_pos_cb((GLFWwindow *)win, x, y);
            }
        } else if (ev->kind == 2) {
            float px = 0.0f;
            float py = 0.0f;
            opencore_surface_map_pointer(ev->x, ev->y, &px, &py);
            opencore_glfw_set_cursor((double)px, (double)py);
            if (win->cursor_pos_cb != NULL) {
                win->cursor_pos_cb((GLFWwindow *)win, (double)px, (double)py);
            }
            if (ev->action == 0) {
                g_mouse_state[GLFW_MOUSE_BUTTON_LEFT] = GLFW_PRESS;
                if (win->mouse_button_cb != NULL) {
                    win->mouse_button_cb((GLFWwindow *)win, GLFW_MOUSE_BUTTON_LEFT, GLFW_PRESS, 0);
                }
            } else if (ev->action == 1 || ev->action == 3) {
                g_mouse_state[GLFW_MOUSE_BUTTON_LEFT] = GLFW_RELEASE;
                if (win->mouse_button_cb != NULL) {
                    win->mouse_button_cb((GLFWwindow *)win, GLFW_MOUSE_BUTTON_LEFT, GLFW_RELEASE, 0);
                }
            }
        } else if (ev->kind == 4) {
            int button = ev->code;
            if (button >= 0 && button <= GLFW_MOUSE_BUTTON_LAST) {
                int action = ev->action == 0 ? GLFW_PRESS : GLFW_RELEASE;
                g_mouse_state[button] = (unsigned char)action;
                if (win->mouse_button_cb != NULL) {
                    win->mouse_button_cb((GLFWwindow *)win, button, action, 0);
                }
            }
        } else if (ev->kind == 1) {
            int key = opencore_android_key_to_glfw(ev->code);
            int action = ev->action == 0 ? GLFW_PRESS : (ev->action == 2 ? GLFW_REPEAT : GLFW_RELEASE);
            if (key >= 0 && key <= GLFW_KEY_LAST) {
                g_key_state[key] = (unsigned char)(action == GLFW_RELEASE ? GLFW_RELEASE : GLFW_PRESS);
                if (win->key_cb != NULL) {
                    win->key_cb((GLFWwindow *)win, key, 0, action, 0);
                }
            }
        } else if (ev->kind == 3) {
            if (win->char_mods_cb != NULL) {
                win->char_mods_cb((GLFWwindow *)win, (unsigned int)ev->code, 0);
            } else if (win->char_cb != NULL) {
                win->char_cb((GLFWwindow *)win, (unsigned int)ev->code);
            }
        }
    }
}

void glfwWaitEvents(void) { glfwPollEvents(); }
void glfwWaitEventsTimeout(double timeout) { (void)timeout; glfwPollEvents(); }
void glfwPostEmptyEvent(void) {}

int glfwGetInputMode(GLFWwindow *handle, int mode) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return GLFW_FALSE;
    switch (mode) {
        case GLFW_CURSOR: return win->cursor_mode;
        case GLFW_STICKY_KEYS: return win->sticky_keys;
        case GLFW_STICKY_MOUSE_BUTTONS: return win->sticky_mouse_buttons;
        default: return GLFW_FALSE;
    }
}

void glfwSetInputMode(GLFWwindow *handle, int mode, int value) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return;
    switch (mode) {
        case GLFW_CURSOR:
            win->cursor_mode = value;
            opencore_glfw_set_grabbing(value == GLFW_CURSOR_DISABLED ? 1 : 0);
            break;
        case GLFW_STICKY_KEYS:
            win->sticky_keys = value ? GLFW_TRUE : GLFW_FALSE;
            break;
        case GLFW_STICKY_MOUSE_BUTTONS:
            win->sticky_mouse_buttons = value ? GLFW_TRUE : GLFW_FALSE;
            break;
        default:
            break;
    }
}

int glfwRawMouseMotionSupported(void) { return GLFW_FALSE; }
const char *glfwGetKeyName(int key, int scancode) {
    (void)scancode;
    static const char letters[][2] = {
        "a","b","c","d","e","f","g","h","i","j","k","l","m",
        "n","o","p","q","r","s","t","u","v","w","x","y","z"
    };
    static const char digits[][2] = {"0","1","2","3","4","5","6","7","8","9"};
    if (key >= GLFW_KEY_A && key <= GLFW_KEY_Z) return letters[key - GLFW_KEY_A];
    if (key >= GLFW_KEY_0 && key <= GLFW_KEY_9) return digits[key - GLFW_KEY_0];
    return NULL;
}
int glfwGetKeyScancode(int key) { (void)key; return -1; }

int glfwGetKey(GLFWwindow *handle, int key) {
    (void)handle;
    if (key < 0 || key > GLFW_KEY_LAST) return GLFW_RELEASE;
    return g_key_state[key];
}

int glfwGetMouseButton(GLFWwindow *handle, int button) {
    (void)handle;
    if (button < 0 || button > GLFW_MOUSE_BUTTON_LAST) return GLFW_RELEASE;
    return g_mouse_state[button];
}

void glfwGetCursorPos(GLFWwindow *handle, double *xpos, double *ypos) {
    (void)handle;
    opencore_glfw_get_cursor(xpos, ypos);
}

void glfwSetCursorPos(GLFWwindow *handle, double xpos, double ypos) {
    (void)handle;
    opencore_glfw_set_cursor(xpos, ypos);
}

GLFWcursor *glfwCreateCursor(const GLFWimage *image, int xhot, int yhot) {
    (void)image; (void)xhot; (void)yhot;
    return (GLFWcursor *)calloc(1, 1);
}

GLFWcursor *glfwCreateStandardCursor(int shape) {
    (void)shape;
    return (GLFWcursor *)calloc(1, 1);
}

void glfwDestroyCursor(GLFWcursor *cursor) { free(cursor); }
void glfwSetCursor(GLFWwindow *handle, GLFWcursor *cursor) { (void)handle; (void)cursor; }

void glfwSetClipboardString(GLFWwindow *handle, const char *string) {
    (void)handle;
    free(g_clipboard);
    g_clipboard = string != NULL ? strdup(string) : NULL;
}

const char *glfwGetClipboardString(GLFWwindow *handle) {
    (void)handle;
    return g_clipboard != NULL ? g_clipboard : "";
}

double glfwGetTime(void) { return now_seconds(); }

void glfwSetTime(double time) {
    sync_time_base();
    g_time_offset = time;
}

uint64_t glfwGetTimerValue(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ull + (uint64_t)ts.tv_nsec;
}

uint64_t glfwGetTimerFrequency(void) { return 1000000000ull; }

void glfwMakeContextCurrent(GLFWwindow *handle) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    g_current_context = win;
    opencore_egl_make_current(win != NULL ? win->egl_ctx : NULL);
    if (win != NULL) sync_window_size(win, 1);
}

GLFWwindow *glfwGetCurrentContext(void) { return (GLFWwindow *)g_current_context; }

void glfwSwapBuffers(GLFWwindow *handle) {
    OcGlfwWindow *win = (OcGlfwWindow *)handle;
    if (win == NULL) return;
    sync_window_size(win, 1);
    opencore_egl_swap_buffers(win->egl_ctx);
}

void glfwSwapInterval(int interval) { opencore_egl_swap_interval(interval); }

int glfwExtensionSupported(const char *extension) {
    (void)extension;
    return GLFW_FALSE;
}

GLFWglproc glfwGetProcAddress(const char *procname) {
    if (procname == NULL) return NULL;
    void *sym = (void *)eglGetProcAddress(procname);
    if (sym == NULL) sym = dlsym(RTLD_DEFAULT, procname);
    return (GLFWglproc)sym;
}

void glfwInitVulkanLoader(PFN_vkGetInstanceProcAddr loader) { (void)loader; }
int glfwVulkanSupported(void) { return GLFW_FALSE; }
const char **glfwGetRequiredInstanceExtensions(uint32_t *count) {
    if (count != NULL) *count = 0;
    return NULL;
}
GLFWvkproc glfwGetInstanceProcAddress(VkInstance instance, const char *procname) {
    (void)instance; (void)procname;
    return NULL;
}
int glfwGetPhysicalDevicePresentationSupport(VkInstance instance, VkPhysicalDevice device, uint32_t queuefamily) {
    (void)instance; (void)device; (void)queuefamily;
    return GLFW_FALSE;
}
VkResult glfwCreateWindowSurface(VkInstance instance, GLFWwindow *window, const VkAllocationCallbacks *allocator, VkSurfaceKHR *surface) {
    (void)instance; (void)window; (void)allocator; (void)surface;
    return VK_ERROR_EXTENSION_NOT_PRESENT;
}

/* LWJGL 3.4.1 IME extension symbols (not part of upstream GLFW 3.4 headers). */
void glfwGetPreeditCursorRectangle(GLFWwindow *window, void *x, void *y, void *w, void *h) {
    (void)window; (void)x; (void)y; (void)w; (void)h;
}
void glfwSetPreeditCursorRectangle(GLFWwindow *window, int x, int y, int w, int h) {
    (void)window; (void)x; (void)y; (void)w; (void)h;
}
void glfwResetPreeditText(GLFWwindow *window) { (void)window; }
long glfwGetPreeditCandidate(GLFWwindow *window, int index, long text_count) {
    (void)window; (void)index; (void)text_count;
    return 0;
}
long glfwSetPreeditCallback(GLFWwindow *window, void *callback) {
    (void)window; (void)callback;
    return 0;
}
long glfwSetIMEStatusCallback(GLFWwindow *window, void *callback) {
    (void)window; (void)callback;
    return 0;
}
long glfwSetPreeditCandidateCallback(GLFWwindow *window, void *callback) {
    (void)window; (void)callback;
    return 0;
}

JNIEXPORT void JNICALL Java_io_opencore_glfw_OpenCoreGl4es_nativeWireGl4es(
    JNIEnv *env, jclass cls, jlong set_gpa, jlong set_fb) {
    (void)env;
    (void)cls;
    opencore_egl_init_gl4es((void *)(uintptr_t)set_gpa, (void *)(uintptr_t)set_fb);
}
