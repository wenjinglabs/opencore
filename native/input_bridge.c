/*
 * opencore clean-room input bridge (Apache-2.0).
 *
 * Lock-protected event queue plus JNI push/pop entry points so Android GLFW /
 * the game input thread can drain touch and key events.
 */
#include "opencore_bridge.h"
#include <pthread.h>
#include <string.h>

/* Keep the backspaces, replacement text and Enter of one long IME edit together. */
#define OC_INPUT_CAPACITY 2048
/* Stay within one consumer poll after a burst without changing normal gestures. */
#define OC_MOTION_BACKLOG 32

static OcInputEvent g_events[OC_INPUT_CAPACITY];
static int g_head = 0;
static int g_tail = 0;
static int g_count = 0;
static pthread_mutex_t g_lock = PTHREAD_MUTEX_INITIALIZER;

/* A relative turn accumulates while an absolute move replaces the last
 * coordinate. Never merge across an input boundary (press, key, text, up). */
static int merge_motion(OcInputEvent event) {
    if (g_count < OC_MOTION_BACKLOG) return 0;
    OcInputEvent *last = &g_events[(g_tail + OC_INPUT_CAPACITY - 1) % OC_INPUT_CAPACITY];
    if (event.kind != last->kind) return 0;
    if (event.kind == OC_INPUT_LOOK) {
        last->x += event.x;
        last->y += event.y;
        return 1;
    }
    if (event.kind == 2 && event.action == 2 && last->action == 2) {
        *last = event;
        return 1;
    }
    return 0;
}

static int push_event(OcInputEvent event) {
    pthread_mutex_lock(&g_lock);
    if (!merge_motion(event) && g_count < OC_INPUT_CAPACITY) {
        g_events[g_tail] = event;
        g_tail = (g_tail + 1) % OC_INPUT_CAPACITY;
        g_count++;
    }
    int count = g_count;
    pthread_mutex_unlock(&g_lock);
    return count;
}

int opencore_input_pop(OcInputEvent *out) {
    if (out == NULL) {
        return 0;
    }
    pthread_mutex_lock(&g_lock);
    if (g_count == 0) {
        pthread_mutex_unlock(&g_lock);
        return 0;
    }
    *out = g_events[g_head];
    g_head = (g_head + 1) % OC_INPUT_CAPACITY;
    g_count--;
    pthread_mutex_unlock(&g_lock);
    return 1;
}

int opencore_input_drain(OcInputEvent *out, int max_events) {
    if (out == NULL || max_events <= 0) {
        return 0;
    }
    pthread_mutex_lock(&g_lock);
    if (g_count == 0) {
        pthread_mutex_unlock(&g_lock);
        return 0;
    }
    int drained = g_count < max_events ? g_count : max_events;
    if (drained == 1) {
        *out = g_events[g_head];
    } else {
        /* The pending FIFO occupies at most two contiguous ring spans.
         * Copy them under the same lock and publish the new cursor/count
         * once. The producer cannot merge into a partially drained batch. */
        int first = OC_INPUT_CAPACITY - g_head;
        if (first > drained) first = drained;
        memcpy(out, &g_events[g_head], (size_t)first * sizeof(*out));
        if (drained > first) {
            memcpy(out + first, g_events, (size_t)(drained - first) * sizeof(*out));
        }
    }
    g_head = (g_head + drained) % OC_INPUT_CAPACITY;
    g_count -= drained;
    pthread_mutex_unlock(&g_lock);
    return drained;
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputKey(
    JNIEnv *env, jobject thiz, jint keycode, jint action) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {1, (int)keycode, (int)action, 0.0f, 0.0f};
    return push_event(event);
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputPointer(
    JNIEnv *env, jobject thiz, jfloat x, jfloat y, jint action) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {2, 0, (int)action, (float)x, (float)y};
    return push_event(event);
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputLook(
    JNIEnv *env, jobject thiz, jfloat dx, jfloat dy) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {OC_INPUT_LOOK, 0, 2, dx, dy};
    return push_event(event);
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputMouseButton(
    JNIEnv *env, jobject thiz, jint button, jint action) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {4, (int)button, (int)action, 0.0f, 0.0f};
    return push_event(event);
}

int opencore_android_key_to_glfw(int keycode) {
    if (keycode >= 29 && keycode <= 54) {
        return 65 + (keycode - 29); /* KEYCODE_A..Z -> GLFW_KEY_A..Z */
    }
    if (keycode >= 7 && keycode <= 16) {
        return 48 + (keycode - 7); /* KEYCODE_0..9 -> GLFW_KEY_0..9 */
    }
    if (keycode >= 131 && keycode <= 142) {
        return 290 + (keycode - 131); /* KEYCODE_F1..F12 -> GLFW_KEY_F1..F12 */
    }
    if (keycode >= 144 && keycode <= 153) {
        return 320 + (keycode - 144); /* KEYCODE_NUMPAD_0..9 -> GLFW_KEY_KP_0..9 */
    }
    switch (keycode) {
        case 4: return 256;   /* BACK -> ESCAPE */
        case 19: return 265;  /* DPAD_UP */
        case 20: return 264;  /* DPAD_DOWN */
        case 21: return 263;  /* DPAD_LEFT */
        case 22: return 262;  /* DPAD_RIGHT */
        case 23: return 257;  /* DPAD_CENTER -> ENTER */
        case 55: return 44;   /* COMMA */
        case 56: return 46;   /* PERIOD */
        case 57: return 342;  /* ALT_LEFT */
        case 58: return 346;  /* ALT_RIGHT */
        case 59: return 340;  /* SHIFT_LEFT */
        case 60: return 344;  /* SHIFT_RIGHT */
        case 61: return 258;  /* TAB */
        case 62: return 32;   /* SPACE */
        case 66: return 257;  /* ENTER */
        case 67: return 259;  /* DEL -> BACKSPACE */
        case 68: return 96;   /* GRAVE */
        case 69: return 45;   /* MINUS */
        case 70: return 61;   /* EQUALS */
        case 71: return 91;   /* LEFT_BRACKET */
        case 72: return 93;   /* RIGHT_BRACKET */
        case 73: return 92;   /* BACKSLASH */
        case 74: return 59;   /* SEMICOLON */
        case 75: return 39;   /* APOSTROPHE */
        case 76: return 47;   /* SLASH */
        case 82: return 348;  /* MENU */
        case 92: return 266;  /* PAGE_UP */
        case 93: return 267;  /* PAGE_DOWN */
        case 111: return 256; /* ESCAPE */
        case 112: return 261; /* FORWARD_DEL -> DELETE */
        case 113: return 341; /* CTRL_LEFT */
        case 114: return 345; /* CTRL_RIGHT */
        case 115: return 280; /* CAPS_LOCK */
        case 116: return 281; /* SCROLL_LOCK */
        case 117: return 343; /* META_LEFT */
        case 118: return 347; /* META_RIGHT */
        case 122: return 268; /* MOVE_HOME */
        case 123: return 269; /* MOVE_END */
        case 124: return 260; /* INSERT */
        case 143: return 282; /* NUM_LOCK */
        case 154: return 331; /* NUMPAD_DIVIDE */
        case 155: return 332; /* NUMPAD_MULTIPLY */
        case 156: return 333; /* NUMPAD_SUBTRACT */
        case 157: return 334; /* NUMPAD_ADD */
        case 158: return 330; /* NUMPAD_DOT */
        case 160: return 335; /* NUMPAD_ENTER */
        case 161: return 336; /* NUMPAD_EQUALS */
        default: return -1;
    }
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeInputChar(
    JNIEnv *env, jobject thiz, jint codepoint) {
    (void)env;
    (void)thiz;
    OcInputEvent event = {3, (int)codepoint, 0, 0.0f, 0.0f};
    return push_event(event);
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativePendingInputCount(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    pthread_mutex_lock(&g_lock);
    int count = g_count;
    pthread_mutex_unlock(&g_lock);
    return count;
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativePollInput(
    JNIEnv *env, jobject thiz, jintArray out) {
    (void)thiz;
    if (out == NULL || (*env)->GetArrayLength(env, out) < 5) {
        return 0;
    }
    OcInputEvent event;
    if (!opencore_input_pop(&event)) {
        return 0;
    }
    jint values[5] = {
        (jint)event.kind,
        (jint)event.code,
        (jint)event.action,
        (jint)(event.x * 1000.0f),
        (jint)(event.y * 1000.0f),
    };
    (*env)->SetIntArrayRegion(env, out, 0, 5, values);
    return values[0];
}
