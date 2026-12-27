/*
 * opencore clean-room SDL3 compatibility layer (Apache-2.0).
 *
 * Minecraft 26.3+ (LWJGL SDL3 bindings) calls the SDL_* C API for windowing,
 * OpenGL context management, input events and clipboard access. This library
 * implements the subset used by Minecraft on Android on top of the existing
 * opencore surface/EGL/input bridge, so the game never needs a desktop or
 * SDLActivity-backed libSDL3 binary.
 */
#include "opencore_bridge.h"

#include <EGL/egl.h>
#include <android/log.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include "gamepads.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define TAG "opencore-sdl"
#define EXPORT __attribute__((visibility("default")))

#define SDL_INIT_VIDEO 0x00000020u
#define SDL_WINDOW_OPENGL 0x00000002ull
#define SDL_WINDOW_INPUT_FOCUS 0x00000200ull
#define SDL_WINDOW_MOUSE_FOCUS 0x00000400ull

#define SDL_EVENT_QUIT 0x100
#define SDL_EVENT_WINDOW_SHOWN 0x202
#define SDL_EVENT_WINDOW_HIDDEN 0x203
#define SDL_EVENT_WINDOW_EXPOSED 0x204
#define SDL_EVENT_WINDOW_MOVED 0x205
#define SDL_EVENT_WINDOW_RESIZED 0x206
#define SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED 0x207
#define SDL_EVENT_WINDOW_MINIMIZED 0x209
#define SDL_EVENT_WINDOW_MAXIMIZED 0x20A
#define SDL_EVENT_WINDOW_RESTORED 0x20B
#define SDL_EVENT_WINDOW_MOUSE_ENTER 0x20C
#define SDL_EVENT_WINDOW_MOUSE_LEAVE 0x20D
#define SDL_EVENT_WINDOW_FOCUS_GAINED 0x20E
#define SDL_EVENT_WINDOW_FOCUS_LOST 0x20F
#define SDL_EVENT_WINDOW_CLOSE_REQUESTED 0x210
#define SDL_EVENT_KEY_DOWN 0x300
#define SDL_EVENT_KEY_UP 0x301
#define SDL_EVENT_TEXT_INPUT 0x303
#define SDL_EVENT_MOUSE_MOTION 0x400
#define SDL_EVENT_MOUSE_BUTTON_DOWN 0x401
#define SDL_EVENT_MOUSE_BUTTON_UP 0x402
#define SDL_EVENT_MOUSE_WHEEL 0x403

#define SDL_GL_RED_SIZE 0
#define SDL_GL_DOUBLEBUFFER 5
#define SDL_GL_DEPTH_SIZE 6
#define SDL_GL_STENCIL_SIZE 7
#define SDL_GL_CONTEXT_MAJOR_VERSION 17
#define SDL_GL_CONTEXT_MINOR_VERSION 18
#define SDL_GL_CONTEXT_PROFILE_MASK 20
#define SDL_GL_CONTEXT_PROFILE_ES 4

#define SDL_EVENT_QUEUE_CAPACITY 64
#define SDL_EVENT_BYTES 128
#define SDL_TEXT_BYTES 64
#define SDL_WINDOW_ID 1u

typedef struct {
    int display_id;
    int format;
    int w;
    int h;
    float pixel_density;
    float refresh_rate;
    int refresh_rate_numerator;
    int refresh_rate_denominator;
    void *internal;
} SdlDisplayMode;

typedef struct {
    int width;
    int height;
    int x;
    int y;
    uint64_t flags;
    int relative_mouse;
    int initial_events_queued;
    void *egl_context;
} SdlWindow;

typedef struct {
    uint8_t bytes[SDL_EVENT_BYTES];
    char text[SDL_TEXT_BYTES];
} SdlEventSlot;

static SdlWindow g_window;
static SdlEventSlot g_event_queue[SDL_EVENT_QUEUE_CAPACITY];
static int g_event_head = 0;
static int g_event_tail = 0;
static int g_event_count = 0;
static char g_event_text[SDL_TEXT_BYTES];
static char g_error[256] = "";
static char g_clipboard[1024] = "";
static uint8_t g_key_state[512];
static uint16_t g_mod_state = 0;
static float g_mouse_x = 0.0f;
static float g_mouse_y = 0.0f;
static uint32_t g_mouse_buttons = 0;
static int g_gl_attrs[64];
static SdlDisplayMode g_display_mode;
static void *g_display_modes[1];
static int g_display_ids[1] = {1};
static uint8_t g_pixel_format_details[32];
static uint8_t g_surface_storage[4][64];
static int g_surface_next = 0;
static pthread_once_t g_ticks_once = PTHREAD_ONCE_INIT;
static uint64_t g_ticks_base_ns;
static void *g_current_gl_context = NULL;

static uint64_t monotonic_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ull + (uint64_t)ts.tv_nsec;
}

static void start_ticks(void) {
    g_ticks_base_ns = monotonic_ns();
}

/* Use a single session-relative clock for SDL timers and event timestamps.
 * Boot-relative values make a newly opened window look idle for hours. */
EXPORT uint64_t SDL_GetTicksNS(void) {
    pthread_once(&g_ticks_once, start_ticks);
    return monotonic_ns() - g_ticks_base_ns;
}

EXPORT uint64_t SDL_GetTicks(void) { return SDL_GetTicksNS() / 1000000ull; }

static void put_u8(uint8_t *b, int off, uint8_t v) { memcpy(b + off, &v, 1); }
static void put_u16(uint8_t *b, int off, uint16_t v) { memcpy(b + off, &v, 2); }
static void put_u32(uint8_t *b, int off, uint32_t v) { memcpy(b + off, &v, 4); }
static void put_i32(uint8_t *b, int off, int32_t v) { memcpy(b + off, &v, 4); }
static void put_u64(uint8_t *b, int off, uint64_t v) { memcpy(b + off, &v, 8); }
static void put_f32(uint8_t *b, int off, float v) { memcpy(b + off, &v, 4); }

static SdlEventSlot *queue_slot(void) {
    if (g_event_count >= SDL_EVENT_QUEUE_CAPACITY) {
        return NULL;
    }
    SdlEventSlot *slot = &g_event_queue[g_event_tail];
    g_event_tail = (g_event_tail + 1) % SDL_EVENT_QUEUE_CAPACITY;
    g_event_count++;
    memset(slot, 0, sizeof(*slot));
    return slot;
}

static void push_window_event(uint32_t type, int data1, int data2) {
    SdlEventSlot *slot = queue_slot();
    if (slot == NULL) return;
    put_u32(slot->bytes, 0, type);
    put_u64(slot->bytes, 8, SDL_GetTicksNS());
    put_u32(slot->bytes, 16, SDL_WINDOW_ID);
    put_i32(slot->bytes, 20, data1);
    put_i32(slot->bytes, 24, data2);
}

static void push_key_event(int scancode, int keycode, uint16_t mods, int down, int repeat) {
    SdlEventSlot *slot = queue_slot();
    if (slot == NULL) return;
    put_u32(slot->bytes, 0, down ? SDL_EVENT_KEY_DOWN : SDL_EVENT_KEY_UP);
    put_u64(slot->bytes, 8, SDL_GetTicksNS());
    put_u32(slot->bytes, 16, SDL_WINDOW_ID);
    put_u32(slot->bytes, 20, 0);
    put_i32(slot->bytes, 24, scancode);
    put_i32(slot->bytes, 28, keycode);
    put_u16(slot->bytes, 32, mods);
    put_u16(slot->bytes, 34, 0);
    put_u8(slot->bytes, 36, down ? 1 : 0);
    put_u8(slot->bytes, 37, repeat ? 1 : 0);
}

static void push_mouse_motion(float x, float y, float xrel, float yrel) {
    SdlEventSlot *slot = queue_slot();
    if (slot == NULL) return;
    put_u32(slot->bytes, 0, SDL_EVENT_MOUSE_MOTION);
    put_u64(slot->bytes, 8, SDL_GetTicksNS());
    put_u32(slot->bytes, 16, SDL_WINDOW_ID);
    put_u32(slot->bytes, 20, 1);
    put_u32(slot->bytes, 24, g_mouse_buttons);
    put_f32(slot->bytes, 28, x);
    put_f32(slot->bytes, 32, y);
    put_f32(slot->bytes, 36, xrel);
    put_f32(slot->bytes, 40, yrel);
}

static void push_mouse_button(uint8_t button, int down, float x, float y) {
    SdlEventSlot *slot = queue_slot();
    if (slot == NULL) return;
    put_u32(slot->bytes, 0, down ? SDL_EVENT_MOUSE_BUTTON_DOWN : SDL_EVENT_MOUSE_BUTTON_UP);
    put_u64(slot->bytes, 8, SDL_GetTicksNS());
    put_u32(slot->bytes, 16, SDL_WINDOW_ID);
    put_u32(slot->bytes, 20, 1);
    put_u8(slot->bytes, 24, button);
    put_u8(slot->bytes, 25, down ? 1 : 0);
    put_u8(slot->bytes, 26, 1);
    put_f32(slot->bytes, 28, x);
    put_f32(slot->bytes, 32, y);
}

static void push_text_input(const char *utf8) {
    SdlEventSlot *slot = queue_slot();
    if (slot == NULL) return;
    put_u32(slot->bytes, 0, SDL_EVENT_TEXT_INPUT);
    put_u64(slot->bytes, 8, SDL_GetTicksNS());
    put_u32(slot->bytes, 16, SDL_WINDOW_ID);
    strncpy(slot->text, utf8, SDL_TEXT_BYTES - 1);
    slot->text[SDL_TEXT_BYTES - 1] = '\0';
    put_u64(slot->bytes, 24, (uint64_t)(uintptr_t)slot->text);
}

static void ensure_initial_events(void) {
    if (g_window.initial_events_queued) return;
    g_window.initial_events_queued = 1;
    {
        int sw = opencore_surface_width();
        int sh = opencore_surface_height();
        if (sw > 0 && sh > 0) {
            g_window.width = sw;
            g_window.height = sh;
        }
        g_display_mode.w = g_window.width;
        g_display_mode.h = g_window.height;
    }
    push_window_event(SDL_EVENT_WINDOW_SHOWN, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_EXPOSED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_FOCUS_GAINED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_RESIZED, g_window.width, g_window.height);
    push_window_event(SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED, g_window.width, g_window.height);
}

static int android_key_to_sdl_scancode(int keycode) {
    if (keycode >= 29 && keycode <= 54) return 4 + (keycode - 29);   /* A..Z */
    if (keycode >= 7 && keycode <= 16) return 30 + (keycode - 7);    /* 1..0 */
    if (keycode >= 131 && keycode <= 142) return 58 + (keycode - 131); /* F1..F12 */
    if (keycode >= 144 && keycode <= 153) return 88 + (keycode - 144); /* keypad 1..0 */
    switch (keycode) {
        case 4: return 41;    /* BACK -> ESCAPE */
        case 19: return 82;   /* DPAD_UP */
        case 20: return 81;   /* DPAD_DOWN */
        case 21: return 80;   /* DPAD_LEFT */
        case 22: return 79;   /* DPAD_RIGHT */
        case 23: return 40;   /* DPAD_CENTER -> RETURN */
        case 55: return 54;   /* COMMA */
        case 56: return 55;   /* PERIOD */
        case 57: return 226;  /* ALT_LEFT */
        case 58: return 230;  /* ALT_RIGHT */
        case 59: return 225;  /* SHIFT_LEFT */
        case 60: return 229;  /* SHIFT_RIGHT */
        case 61: return 43;   /* TAB */
        case 62: return 44;   /* SPACE */
        case 66: return 40;   /* ENTER */
        case 67: return 42;   /* DEL -> BACKSPACE */
        case 68: return 53;   /* GRAVE */
        case 69: return 45;   /* MINUS */
        case 70: return 46;   /* EQUALS */
        case 71: return 47;   /* LEFT_BRACKET */
        case 72: return 48;   /* RIGHT_BRACKET */
        case 73: return 49;   /* BACKSLASH */
        case 74: return 51;   /* SEMICOLON */
        case 75: return 52;   /* APOSTROPHE */
        case 76: return 56;   /* SLASH */
        case 82: return 101;  /* MENU */
        case 92: return 75;   /* PAGE_UP */
        case 93: return 78;   /* PAGE_DOWN */
        case 111: return 41;  /* ESCAPE */
        case 112: return 76;  /* FORWARD_DEL -> DELETE */
        case 113: return 224; /* CTRL_LEFT */
        case 114: return 228; /* CTRL_RIGHT */
        case 115: return 57;  /* CAPS_LOCK */
        case 116: return 70;  /* SCROLL_LOCK */
        case 117: return 227; /* META_LEFT */
        case 118: return 231; /* META_RIGHT */
        case 122: return 74;  /* MOVE_HOME */
        case 123: return 77;  /* MOVE_END */
        case 124: return 73;  /* INSERT */
        case 143: return 83;  /* NUM_LOCK */
        case 154: return 84;  /* NUMPAD_DIVIDE */
        case 155: return 85;  /* NUMPAD_MULTIPLY */
        case 156: return 86;  /* NUMPAD_SUBTRACT */
        case 157: return 87;  /* NUMPAD_ADD */
        case 158: return 99;  /* NUMPAD_DOT */
        case 160: return 88;  /* NUMPAD_ENTER */
        case 161: return 103; /* NUMPAD_EQUALS */
        default: return 0;
    }
}

static int scancode_to_keycode(int scancode) {
    if (scancode >= 4 && scancode <= 29) return 'a' + (scancode - 4);
    if (scancode >= 30 && scancode <= 39) return scancode == 39 ? '0' : ('1' + (scancode - 30));
    switch (scancode) {
        case 40: return 0x000D; /* RETURN */
        case 41: return 0x001B; /* ESCAPE */
        case 42: return 0x0008; /* BACKSPACE */
        case 43: return 0x0009; /* TAB */
        case 44: return 0x0020; /* SPACE */
        case 45: return '-';
        case 46: return '=';
        case 47: return '[';
        case 48: return ']';
        case 49: return '\\';
        case 51: return ';';
        case 52: return '\'';
        case 53: return '`';
        case 54: return ',';
        case 55: return '.';
        case 56: return '/';
        case 57: return 0x40000039; /* CAPSLOCK */
        case 58: return 0x4000003A; /* F1 */
        default: return scancode >= 58 && scancode <= 69 ? (0x4000003A + (scancode - 58)) : 0;
    }
}

static uint16_t update_mods(int keycode, int down) {
    if (keycode == 59 || keycode == 60) {
        if (down) g_mod_state |= 0x0003; else g_mod_state &= (uint16_t)~0x0003;
    } else if (keycode == 113 || keycode == 114) {
        if (down) g_mod_state |= 0x00C0; else g_mod_state &= (uint16_t)~0x00C0;
    } else if (keycode == 57 || keycode == 58) {
        if (down) g_mod_state |= 0x0100; else g_mod_state &= (uint16_t)~0x0100;
    }
    return g_mod_state;
}

static int pump_input_batch(void) {
    /* A pointer down/up emits a motion followed by a button event. Leave
     * unconsumed input on the producer queue until both events will fit. */
    OcInputEvent batch[SDL_EVENT_QUEUE_CAPACITY / 2];
    int capacity = (SDL_EVENT_QUEUE_CAPACITY - g_event_count) / 2;
    int count = opencore_input_drain(batch, capacity);
    for (int i = 0; i < count; i++) {
        const OcInputEvent *ev = &batch[i];
        if (ev->kind == 1) {
            int scancode = android_key_to_sdl_scancode(ev->code);
            int keycode = scancode_to_keycode(scancode);
            int down = ev->action != 1 && ev->action != 3;
            int repeat = ev->action == 2;
            uint16_t mods = update_mods(ev->code, down);
            if (scancode >= 0 && scancode < (int)sizeof(g_key_state)) {
                g_key_state[scancode] = (uint8_t)(down ? 1 : 0);
            }
            push_key_event(scancode, keycode, mods, down, repeat);
        } else if (ev->kind == OC_INPUT_LOOK) {
            if (g_window.relative_mouse) {
                g_mouse_x += ev->x;
                g_mouse_y += ev->y;
                push_mouse_motion(g_mouse_x, g_mouse_y, ev->x, ev->y);
            }
        } else if (ev->kind == 2) {
            float nx = 0.0f;
            float ny = 0.0f;
            opencore_surface_map_pointer(ev->x, ev->y, &nx, &ny);
            if (nx == 0.0f && ny == 0.0f) {
                nx = g_mouse_x;
                ny = g_mouse_y;
            }
            float xrel = nx - g_mouse_x;
            float yrel = ny - g_mouse_y;
            g_mouse_x = nx;
            g_mouse_y = ny;
            push_mouse_motion(nx, ny, xrel, yrel);
            if (ev->action == 0) {
                g_mouse_buttons |= 1u;
                push_mouse_button(1, 1, nx, ny);
            } else if (ev->action == 1 || ev->action == 3) {
                g_mouse_buttons &= ~1u;
                push_mouse_button(1, 0, nx, ny);
            }
        } else if (ev->kind == 4) {
            uint8_t button = ev->code == 0 ? 1 : (ev->code == 1 ? 3 : 2);
            int down = ev->action == 0;
            if (button == 1) {
                if (down) g_mouse_buttons |= 1u; else g_mouse_buttons &= ~1u;
            } else if (button == 2) {
                if (down) g_mouse_buttons |= 4u; else g_mouse_buttons &= ~4u;
            } else if (button == 3) {
                if (down) g_mouse_buttons |= 2u; else g_mouse_buttons &= ~2u;
            }
            push_mouse_button(button, down, g_mouse_x, g_mouse_y);
        } else if (ev->kind == 3) {
            unsigned int cp = (unsigned int)ev->code;
            char buf[8];
            size_t len = 0;
            if (cp < 0x80) {
                buf[len++] = (char)cp;
            } else if (cp < 0x800) {
                buf[len++] = (char)(0xC0 | (cp >> 6));
                buf[len++] = (char)(0x80 | (cp & 0x3F));
            } else if (cp < 0x10000) {
                buf[len++] = (char)(0xE0 | (cp >> 12));
                buf[len++] = (char)(0x80 | ((cp >> 6) & 0x3F));
                buf[len++] = (char)(0x80 | (cp & 0x3F));
            } else {
                buf[len++] = (char)(0xF0 | (cp >> 18));
                buf[len++] = (char)(0x80 | ((cp >> 12) & 0x3F));
                buf[len++] = (char)(0x80 | ((cp >> 6) & 0x3F));
                buf[len++] = (char)(0x80 | (cp & 0x3F));
            }
            buf[len] = '\0';
            push_text_input(buf);
        }
    }
    return count;
}

int oc_sdl_event_room(void) { return SDL_EVENT_QUEUE_CAPACITY - g_event_count; }

void oc_sdl_pad_event(uint32_t type, uint32_t id, int index, int value) {
    SdlEventSlot *slot = queue_slot();
    if (!slot) return;
    put_u32(slot->bytes, 0, type);
    put_u64(slot->bytes, 8, SDL_GetTicksNS());
    put_u32(slot->bytes, 16, id);
    if (type == 0x600 || type == 0x650) {
        put_u8(slot->bytes, 20, (uint8_t)index);
        put_u16(slot->bytes, 24, (uint16_t)value);
    } else if (type == 0x602 || type == 0x603 || type == 0x604 || type == 0x651 || type == 0x652) {
        put_u8(slot->bytes, 20, (uint8_t)index);
        put_u8(slot->bytes, 21, (uint8_t)value);
    }
}

static void pump_input_events(void) {
    /* A batch of relative moves while the cursor is unlocked produces no
     * SDL events. Do not delay a queued key release behind those moves. */
    while (pump_input_batch() > 0 && g_event_count == 0) {}
    oc_sdl_poll_pads();
}

EXPORT const char *SDL_GetError(void) { return g_error; }

EXPORT bool SDL_SetAppMetadataProperty(const char *name, const char *value) {
    (void)name; (void)value; return true;
}

EXPORT bool SDL_SetHint(const char *name, const char *value) {
    (void)name; (void)value; return true;
}

EXPORT bool SDL_Init(uint32_t flags) {
    (void)flags;
    g_error[0] = '\0';
    pthread_once(&g_ticks_once, start_ticks);
    return true;
}

EXPORT void SDL_Quit(void) {}

EXPORT const char *SDL_GetPlatform(void) { return "Android"; }

EXPORT bool SDL_SetLogOutputFunction(void *callback, void *userdata) {
    (void)callback; (void)userdata; return true;
}

EXPORT void SDL_SetLogPriorities(int priority) { (void)priority; }

EXPORT int *SDL_GetDisplays(int *count) {
    if (count != NULL) *count = 1;
    return g_display_ids;
}

EXPORT int SDL_GetPrimaryDisplay(void) { return g_display_ids[0]; }

EXPORT const char *SDL_GetDisplayName(int displayID) {
    (void)displayID; return "Android Display";
}

EXPORT bool SDL_GetDisplayBounds(int displayID, int *rect) {
    (void)displayID;
    if (rect == NULL) return false;
    int w = opencore_surface_width();
    int h = opencore_surface_height();
    if (w <= 0) w = 1280;
    if (h <= 0) h = 720;
    rect[0] = 0; rect[1] = 0; rect[2] = w; rect[3] = h;
    return true;
}

static void refresh_display_mode(void) {
    int rate = opencore_surface_refresh_millihz();
    g_display_mode.display_id = g_display_ids[0];
    g_display_mode.pixel_density = 1.0f;
    g_display_mode.refresh_rate = (float)rate / 1000.0f;
    g_display_mode.refresh_rate_numerator = rate % 1000 == 0 ? rate / 1000 : rate;
    g_display_mode.refresh_rate_denominator = rate % 1000 == 0 ? 1 : 1000;
}

EXPORT SdlDisplayMode *SDL_GetCurrentDisplayMode(int displayID) {
    refresh_display_mode();
    (void)displayID;
    int w = opencore_surface_width();
    int h = opencore_surface_height();
    if (w > 0) g_display_mode.w = w;
    if (h > 0) g_display_mode.h = h;
    return &g_display_mode;
}

EXPORT SdlDisplayMode *SDL_GetDesktopDisplayMode(int displayID) {
    return SDL_GetCurrentDisplayMode(displayID);
}

EXPORT SdlDisplayMode **SDL_GetFullscreenDisplayModes(int displayID, int *count) {
    if (count != NULL) *count = 1;
    g_display_modes[0] = SDL_GetCurrentDisplayMode(displayID);
    return (SdlDisplayMode **)g_display_modes;
}

EXPORT bool SDL_GetClosestFullscreenDisplayMode(
    int displayID, int w, int h, float refresh_rate, bool include_high_density,
    SdlDisplayMode *closest) {
    (void)w; (void)h; (void)refresh_rate; (void)include_high_density;
    if (closest != NULL) *closest = *SDL_GetCurrentDisplayMode(displayID);
    return true;
}

EXPORT SdlWindow *SDL_CreateWindow(const char *title, int w, int h, uint64_t flags) {
    (void)title;
    memset(&g_window, 0, sizeof(g_window));
    g_window.width = w > 0 ? w : 1280;
    g_window.height = h > 0 ? h : 720;
    g_window.flags = flags | SDL_WINDOW_INPUT_FOCUS | SDL_WINDOW_MOUSE_FOCUS;
    refresh_display_mode();
    g_display_mode.format = 0;
    g_display_mode.w = opencore_surface_width() > 0 ? opencore_surface_width() : g_window.width;
    g_display_mode.h = opencore_surface_height() > 0 ? opencore_surface_height() : g_window.height;
    g_display_mode.internal = NULL;
    ensure_initial_events();
    return &g_window;
}

EXPORT void SDL_DestroyWindow(SdlWindow *window) {
    (void)window;
}

EXPORT const char *SDL_GetCurrentVideoDriver(void) { return "android"; }

EXPORT bool SDL_ShowWindow(SdlWindow *window) {
    (void)window;
    ensure_initial_events();
    return true;
}

EXPORT bool SDL_SyncWindow(SdlWindow *window) {
    (void)window; return true;
}

EXPORT bool SDL_RestoreWindow(SdlWindow *window) {
    (void)window; return true;
}

EXPORT bool SDL_SetWindowTitle(SdlWindow *window, const char *title) {
    (void)window; (void)title; return true;
}

EXPORT bool SDL_SetWindowSize(SdlWindow *window, int w, int h) {
    if (window != NULL) {
        if (w > 0) window->width = w;
        if (h > 0) window->height = h;
    }
    return true;
}

EXPORT bool SDL_SetWindowPosition(SdlWindow *window, int x, int y) {
    if (window != NULL) {
        window->x = x;
        window->y = y;
    }
    return true;
}

EXPORT bool SDL_GetWindowPosition(SdlWindow *window, int *x, int *y) {
    if (x != NULL) *x = window != NULL ? window->x : 0;
    if (y != NULL) *y = window != NULL ? window->y : 0;
    return true;
}

EXPORT bool SDL_SetWindowMinimumSize(SdlWindow *window, int w, int h) {
    (void)window; (void)w; (void)h; return true;
}

EXPORT bool SDL_SetWindowMaximumSize(SdlWindow *window, int w, int h) {
    (void)window; (void)w; (void)h; return true;
}

EXPORT bool SDL_SetWindowBordered(SdlWindow *window, bool bordered) {
    (void)window; (void)bordered; return true;
}

EXPORT bool SDL_SetWindowFullscreen(SdlWindow *window, bool fullscreen) {
    (void)window; (void)fullscreen; return true;
}

EXPORT bool SDL_SetWindowFullscreenMode(SdlWindow *window, const SdlDisplayMode *mode) {
    (void)window; (void)mode; return true;
}

EXPORT const SdlDisplayMode *SDL_GetWindowFullscreenMode(SdlWindow *window) {
    (void)window; return NULL;
}

EXPORT bool SDL_SetWindowIcon(SdlWindow *window, void *icon) {
    (void)window; (void)icon; return true;
}

EXPORT bool SDL_SetWindowMouseGrab(SdlWindow *window, bool grabbed) {
    (void)window; (void)grabbed; return true;
}

EXPORT bool SDL_SetWindowRelativeMouseMode(SdlWindow *window, bool enabled) {
    if (window != NULL) {
        window->relative_mouse = enabled ? 1 : 0;
        opencore_glfw_set_grabbing(window->relative_mouse);
    }
    return true;
}

EXPORT bool SDL_GetWindowRelativeMouseMode(SdlWindow *window) {
    return window != NULL && window->relative_mouse != 0;
}

EXPORT uint64_t SDL_GetWindowFlags(SdlWindow *window) {
    return window != NULL ? window->flags : 0;
}

EXPORT bool SDL_GetWindowSizeInPixels(SdlWindow *window, int *w, int *h) {
    int sw = opencore_surface_width();
    int sh = opencore_surface_height();
    if (window != NULL) {
        if (sw > 0) window->width = sw;
        if (sh > 0) window->height = sh;
        if (w != NULL) *w = window->width > 0 ? window->width : 1280;
        if (h != NULL) *h = window->height > 0 ? window->height : 720;
    } else {
        if (w != NULL) *w = sw > 0 ? sw : 1280;
        if (h != NULL) *h = sh > 0 ? sh : 720;
    }
    return true;
}

EXPORT bool SDL_GetWindowSize(SdlWindow *window, int *w, int *h) {
    return SDL_GetWindowSizeInPixels(window, w, h);
}

EXPORT float SDL_GetWindowPixelDensity(SdlWindow *window) {
    (void)window; return 1.0f;
}

EXPORT uint32_t SDL_GetWindowProperties(SdlWindow *window) {
    (void)window; return 1u;
}

EXPORT int SDL_GetDisplayForWindow(SdlWindow *window) {
    (void)window; return g_display_ids[0];
}

EXPORT SdlWindow *SDL_GetWindowFromEvent(const uint8_t *event) {
    (void)event; return &g_window;
}

static void *g_gl_library = NULL;
static int g_gl_library_tried = 0;

static void ensure_gl_library(void) {
    if (g_gl_library_tried) return;
    g_gl_library_tried = 1;
    const char *name = getenv("LIBGL_NAME");
    if (name == NULL || name[0] == '\0') return;
    if (strchr(name, '/') != NULL) {
        g_gl_library = dlopen(name, RTLD_NOW | RTLD_GLOBAL);
        return;
    }
    const char *ld_path = getenv("LD_LIBRARY_PATH");
    if (ld_path != NULL) {
        const char *cursor = ld_path;
        while (*cursor != '\0') {
            const char *sep = strchr(cursor, ':');
            size_t len = sep != NULL ? (size_t)(sep - cursor) : strlen(cursor);
            if (len > 0 && len < 1024) {
                char candidate[1280];
                snprintf(candidate, sizeof(candidate), "%.*s/%s", (int)len, cursor, name);
                g_gl_library = dlopen(candidate, RTLD_NOW | RTLD_GLOBAL);
                if (g_gl_library != NULL) return;
            }
            if (sep == NULL) break;
            cursor = sep + 1;
        }
    }
    g_gl_library = dlopen(name, RTLD_NOW | RTLD_GLOBAL);
}

EXPORT void *SDL_GL_GetProcAddress(const char *proc) {
    if (proc == NULL) return NULL;
    ensure_gl_library();
    if (g_gl_library != NULL) {
        void *renderer_sym = dlsym(g_gl_library, proc);
        if (renderer_sym != NULL) return renderer_sym;
    }
    void *sym = (void *)(uintptr_t)eglGetProcAddress(proc);
    if (sym != NULL) return sym;
    return dlsym(RTLD_DEFAULT, proc);
}

EXPORT bool SDL_GL_LoadLibrary(const char *path) {
    (void)path; return true;
}

EXPORT void SDL_GL_UnloadLibrary(void) {}

EXPORT bool SDL_GL_SetAttribute(int attr, int value) {
    if (attr >= 0 && attr < (int)(sizeof(g_gl_attrs) / sizeof(g_gl_attrs[0]))) {
        g_gl_attrs[attr] = value;
    }
    return true;
}

EXPORT bool SDL_GL_GetAttribute(int attr, int *value) {
    if (value == NULL) return false;
    int stored = (attr >= 0 && attr < (int)(sizeof(g_gl_attrs) / sizeof(g_gl_attrs[0])))
        ? g_gl_attrs[attr] : 0;
    if (attr == SDL_GL_CONTEXT_MAJOR_VERSION) *value = stored != 0 ? stored : 3;
    else if (attr == SDL_GL_CONTEXT_MINOR_VERSION) *value = stored != 0 ? stored : 0;
    else if (attr == SDL_GL_CONTEXT_PROFILE_MASK) *value = stored != 0 ? stored : SDL_GL_CONTEXT_PROFILE_ES;
    else *value = stored;
    return true;
}

EXPORT void *SDL_GL_CreateContext(SdlWindow *window) {
    void *ctx = opencore_egl_create_context(NULL);
    if (ctx == NULL) {
        snprintf(g_error, sizeof(g_error), "failed to create EGL context");
        return NULL;
    }
    opencore_egl_make_current(ctx);
    g_current_gl_context = ctx;
    if (window != NULL) window->egl_context = ctx;
    return ctx;
}

EXPORT bool SDL_GL_DestroyContext(void *context) {
    if (context != NULL && g_current_gl_context == context) {
        opencore_egl_make_current(NULL);
        g_current_gl_context = NULL;
    }
    return true;
}

EXPORT bool SDL_GL_MakeCurrent(SdlWindow *window, void *context) {
    if (window != NULL) window->egl_context = context;
    g_current_gl_context = context;
    opencore_egl_make_current(context);
    return true;
}

EXPORT bool SDL_GL_SetSwapInterval(int interval) {
    return opencore_egl_swap_interval(interval) != 0;
}

EXPORT bool SDL_GL_GetSwapInterval(int *interval) {
    return opencore_egl_get_swap_interval(interval) != 0;
}

EXPORT bool SDL_GL_SwapWindow(SdlWindow *window) {
    int sw = opencore_surface_width();
    int sh = opencore_surface_height();
    if (window != NULL) {
        if (sw > 0) window->width = sw;
        if (sh > 0) window->height = sh;
    }
    void *context = g_current_gl_context != NULL ? g_current_gl_context : g_window.egl_context;
    if (context != NULL) {
        opencore_egl_swap_buffers(context);
    }
    return true;
}

EXPORT bool SDL_PollEvent(uint8_t *event) {
    if (g_event_count == 0) pump_input_events();
    if (event == NULL || g_event_count == 0) return false;
    SdlEventSlot *slot = &g_event_queue[g_event_head];
    g_event_head = (g_event_head + 1) % SDL_EVENT_QUEUE_CAPACITY;
    g_event_count--;
    memcpy(event, slot->bytes, SDL_EVENT_BYTES);
    uint32_t type = 0;
    memcpy(&type, slot->bytes, 4);
    if (type == SDL_EVENT_TEXT_INPUT) {
        strncpy(g_event_text, slot->text, SDL_TEXT_BYTES - 1);
        g_event_text[SDL_TEXT_BYTES - 1] = '\0';
        put_u64(event, 24, (uint64_t)(uintptr_t)g_event_text);
    }
    return true;
}

EXPORT void SDL_PumpEvents(void) { pump_input_events(); }

EXPORT void SDL_FlushEvents(uint32_t min_type, uint32_t max_type) {
    (void)min_type; (void)max_type;
    g_event_head = g_event_tail = g_event_count = 0;
}

EXPORT uint8_t *SDL_GetKeyboardState(void) { return g_key_state; }

EXPORT uint16_t SDL_GetModState(void) { return g_mod_state; }

EXPORT int SDL_GetKeyFromScancode(int scancode, uint16_t modstate, bool compose) {
    (void)modstate; (void)compose;
    return scancode_to_keycode(scancode);
}

EXPORT const char *SDL_GetKeyName(int key) {
    (void)key; return "Unknown";
}

EXPORT bool SDL_StartTextInput(SdlWindow *window) { (void)window; return true; }
EXPORT bool SDL_StopTextInput(SdlWindow *window) { (void)window; return true; }
EXPORT bool SDL_SetTextInputArea(SdlWindow *window, const int *rect, int cursor) {
    (void)window; (void)rect; (void)cursor; return true;
}
EXPORT bool SDL_ClearComposition(SdlWindow *window) { (void)window; return true; }

EXPORT uint32_t SDL_GetMouseState(float *x, float *y) {
    if (x != NULL) *x = g_mouse_x;
    if (y != NULL) *y = g_mouse_y;
    return g_mouse_buttons;
}

EXPORT uint32_t SDL_GetGlobalMouseState(float *x, float *y) {
    return SDL_GetMouseState(x, y);
}

EXPORT bool SDL_ShowCursor(void) { return true; }
EXPORT bool SDL_HideCursor(void) { return true; }
EXPORT void *SDL_CreateSystemCursor(int id) { (void)id; return (void *)1; }
EXPORT void *SDL_GetDefaultCursor(void) { return (void *)1; }
EXPORT bool SDL_SetCursor(void *cursor) { (void)cursor; return true; }
EXPORT void SDL_WarpMouseInWindow(SdlWindow *window, float x, float y) {
    (void)window;
    g_mouse_x = x;
    g_mouse_y = y;
}

EXPORT char *SDL_GetClipboardText(void) { return g_clipboard; }

EXPORT bool SDL_SetClipboardText(const char *text) {
    if (text == NULL) {
        g_clipboard[0] = '\0';
        return true;
    }
    strncpy(g_clipboard, text, sizeof(g_clipboard) - 1);
    g_clipboard[sizeof(g_clipboard) - 1] = '\0';
    return true;
}

EXPORT void *SDL_CreateSurfaceFrom(int w, int h, int format, void *pixels, int pitch) {
    uint8_t *surface = g_surface_storage[g_surface_next % 4];
    g_surface_next++;
    memset(surface, 0, 64);
    put_i32(surface, 4, format);
    put_i32(surface, 8, w);
    put_i32(surface, 12, h);
    put_i32(surface, 16, pitch);
    put_u64(surface, 24, (uint64_t)(uintptr_t)pixels);
    return surface;
}

EXPORT void SDL_DestroySurface(void *surface) { (void)surface; }
EXPORT bool SDL_AddSurfaceAlternateImage(void *surface, void *image) {
    (void)surface; (void)image; return true;
}

EXPORT void *SDL_GetPixelFormatDetails(int format) {
    (void)format;
    memset(g_pixel_format_details, 0, sizeof(g_pixel_format_details));
    put_i32(g_pixel_format_details, 0, format);
    put_u8(g_pixel_format_details, 4, 32);
    put_u8(g_pixel_format_details, 5, 4);
    put_u8(g_pixel_format_details, 24, 8);
    put_u8(g_pixel_format_details, 25, 8);
    put_u8(g_pixel_format_details, 26, 8);
    put_u8(g_pixel_format_details, 27, 8);
    put_u8(g_pixel_format_details, 28, 0);
    put_u8(g_pixel_format_details, 29, 8);
    put_u8(g_pixel_format_details, 30, 16);
    put_u8(g_pixel_format_details, 31, 24);
    return g_pixel_format_details;
}

EXPORT void *SDL_GetPointerProperty(uint32_t properties, const char *name, void *default_value) {
    (void)properties; (void)name; return default_value;
}

EXPORT bool SDL_ShowMessageBox(const void *data, int *buttonid) {
    (void)data;
    if (buttonid != NULL) *buttonid = 0;
    return true;
}

EXPORT bool SDL_ShowSimpleMessageBox(int flags, const char *title, const char *message, SdlWindow *window) {
    (void)flags; (void)window;
    __android_log_print(ANDROID_LOG_INFO, TAG, "message box: %s: %s", title ? title : "", message ? message : "");
    return true;
}

EXPORT bool SDL_OpenURL(const char *url) { (void)url; return false; }

EXPORT void SDL_free(void *mem) { oc_sdl_free_pad_ids(mem); }

EXPORT bool SDL_Vulkan_LoadLibrary(const char *path) { (void)path; return false; }
EXPORT void SDL_Vulkan_UnloadLibrary(void) {}
EXPORT void *SDL_Vulkan_GetInstanceExtensions(void) { return NULL; }
EXPORT void *SDL_Vulkan_GetVkGetInstanceProcAddr(void) { return NULL; }
EXPORT bool SDL_Vulkan_CreateSurface(SdlWindow *window, void *instance, void *allocator, void **surface) {
    (void)window; (void)instance; (void)allocator;
    if (surface != NULL) *surface = NULL;
    return false;
}
EXPORT bool SDL_Vulkan_GetPresentationSupport(void *instance, void *physical_device, uint32_t queue_family_index) {
    (void)instance; (void)physical_device; (void)queue_family_index; return false;
}
