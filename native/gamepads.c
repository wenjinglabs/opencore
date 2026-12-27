#include "gamepads.h"
#include <jni.h>
#include <pthread.h>

#define EVENT_CAP 512
typedef struct {
    OcPadEvent events[EVENT_CAP];
    unsigned head, tail;
} Pending;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static OcPad pads[OC_PADS];
static uint32_t generation[OC_PADS];
static Pending sdl_events, glfw_events;

static void push(Pending *queue, OcPadEvent e) {
    if (queue->tail - queue->head == EVENT_CAP) queue->head++;
    queue->events[queue->tail++ % EVENT_CAP] = e;
}

bool oc_pad_event(bool for_sdl, OcPadEvent *out) {
    Pending *queue = for_sdl ? &sdl_events : &glfw_events;
    pthread_mutex_lock(&lock);
    bool present = queue->tail != queue->head;
    if (present) *out = queue->events[queue->head++ % EVENT_CAP];
    pthread_mutex_unlock(&lock);
    return present;
}

bool oc_pad_get(int slot, OcPad *out) {
    if (slot < 0 || slot >= OC_PADS) return false;
    pthread_mutex_lock(&lock);
    *out = pads[slot];
    pthread_mutex_unlock(&lock);
    return out->id != 0;
}

int oc_pad_list(uint32_t *ids) {
    int count = 0;
    pthread_mutex_lock(&lock);
    for (int i = 0; i < OC_PADS; ++i) {
        if (pads[i].id) ids[count++] = pads[i].id;
    }
    pthread_mutex_unlock(&lock);
    ids[count] = 0;
    return count;
}

int16_t oc_pad_axis(int index, float value) {
    return (int16_t)(value * ((index < 4 && value < 0) ? 32768 : 32767));
}

uint8_t oc_pad_hat(uint16_t buttons) {
    return (buttons >> 11) & 15;
}

static float normalize(float value, float low) {
    if (value != value) return 0;
    return value < low ? low : value > 1.0f ? 1.0f : value;
}

void oc_pad_update(int slot, const OcPad *snapshot) {
    if (slot < 0 || slot >= OC_PADS) return;
    pthread_mutex_lock(&lock);
    OcPad *old = pads + slot;
    if (!snapshot) {
        if (old->id) {
            OcPadEvent e = { old->id, OC_REMOVED, slot, 0 };
            push(&glfw_events, e);
            push(&sdl_events, e);
        }
        *old = (OcPad){0};
        pthread_mutex_unlock(&lock);
        return;
    }
    if (!old->id) {
        generation[slot] = (generation[slot] + 1) & 0x07ffffffu;
        old->id = generation[slot] * OC_PADS + slot + 1;
        OcPadEvent e = { old->id, OC_ADDED, slot, 0 };
        push(&glfw_events, e);
        push(&sdl_events, e);
    }
    for (int i = 0; i < OC_AXES; ++i) {
        float value = normalize(snapshot->axes[i], i < 4 ? -1.0f : 0.0f);
        int16_t scaled = oc_pad_axis(i, value);
        if (scaled != oc_pad_axis(i, old->axes[i])) {
            push(&sdl_events, (OcPadEvent){old->id, OC_AXIS, i, scaled});
        }
        old->axes[i] = value;
    }
    uint16_t next = snapshot->buttons & 0x7fff;
    uint16_t changed = old->buttons ^ next;
    for (int i = 0; i < OC_BUTTONS; ++i) {
        if ((changed >> i) & 1) {
            push(&sdl_events, (OcPadEvent){old->id, OC_BUTTON, i, (next >> i) & 1});
        }
    }
    if (oc_pad_hat(changed)) push(&sdl_events, (OcPadEvent){old->id, OC_HAT, 0, oc_pad_hat(next)});
    old->buttons = next;
    pthread_mutex_unlock(&lock);
}

JNIEXPORT void JNICALL Java_io_opencore_core_GamepadInput_submit(
    JNIEnv *env, jclass cls, jint slot, jint buttons, jfloat lx, jfloat ly,
    jfloat rx, jfloat ry, jfloat lt, jfloat rt) {
    (void)env; (void)cls;
    OcPad pad = {0, (uint16_t)buttons, {lx, ly, rx, ry, lt, rt}};
    oc_pad_update(slot, buttons < 0 ? NULL : &pad);
}
