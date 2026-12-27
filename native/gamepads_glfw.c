#define GLFW_INCLUDE_NONE
#include "third_party/glfw/glfw3.h"
#include "gamepads.h"
#include <string.h>

static GLFWjoystickfun listener;
static void *user[OC_PADS];
static GLFWgamepadstate cached[OC_PADS];
static unsigned char hats[OC_PADS];

static void unpack(const OcPad *pad, GLFWgamepadstate *out) {
    for (int i = 0; i < OC_BUTTONS; ++i) out->buttons[i] = (pad->buttons >> i) & 1;
    for (int i = 0; i < OC_AXES; ++i) {
        out->axes[i] = i >= 4 ? pad->axes[i] * 2 - 1 : pad->axes[i];
    }
}

int glfwJoystickPresent(int jid) {
    OcPad pad;
    return oc_pad_get(jid, &pad);
}

int glfwJoystickIsGamepad(int jid) { return glfwJoystickPresent(jid); }

const char *glfwGetJoystickName(int jid) {
    return glfwJoystickPresent(jid) ? "Android Standard Gamepad" : NULL;
}

const char *glfwGetGamepadName(int jid) { return glfwGetJoystickName(jid); }

const char *glfwGetJoystickGUID(int jid) {
    return glfwJoystickPresent(jid) ? "000000004f70656e436f726550616400" : NULL;
}

int glfwGetGamepadState(int jid, GLFWgamepadstate *state) {
    if (!state) return GLFW_FALSE;
    memset(state, 0, sizeof(*state));
    OcPad pad;
    if (!oc_pad_get(jid, &pad)) return GLFW_FALSE;
    unpack(&pad, state);
    return GLFW_TRUE;
}

const float *glfwGetJoystickAxes(int jid, int *count) {
    OcPad pad;
    if (count) *count = 0;
    if (!oc_pad_get(jid, &pad)) return NULL;
    unpack(&pad, cached + jid);
    if (count) *count = OC_AXES;
    return cached[jid].axes;
}

const unsigned char *glfwGetJoystickButtons(int jid, int *count) {
    OcPad pad;
    if (count) *count = 0;
    if (!oc_pad_get(jid, &pad)) return NULL;
    unpack(&pad, cached + jid);
    if (count) *count = OC_BUTTONS;
    return cached[jid].buttons;
}

const unsigned char *glfwGetJoystickHats(int jid, int *count) {
    OcPad pad;
    if (count) *count = 0;
    if (!oc_pad_get(jid, &pad)) return NULL;
    hats[jid] = oc_pad_hat(pad.buttons);
    if (count) *count = 1;
    return hats + jid;
}

void glfwSetJoystickUserPointer(int jid, void *ptr) {
    if (glfwJoystickPresent(jid)) user[jid] = ptr;
}

void *glfwGetJoystickUserPointer(int jid) {
    return glfwJoystickPresent(jid) ? user[jid] : NULL;
}

GLFWjoystickfun glfwSetJoystickCallback(GLFWjoystickfun next) {
    GLFWjoystickfun old = listener;
    listener = next;
    return old;
}

void oc_glfw_poll_pads(void) {
    OcPadEvent event;
    while (oc_pad_event(false, &event)) {
        if (listener) listener(event.index, event.kind == OC_ADDED ? GLFW_CONNECTED : GLFW_DISCONNECTED);
        if (event.kind == OC_REMOVED) user[event.index] = NULL;
    }
}

/* Already normalized by Android. No custom desktop mappings are imported. */
int glfwUpdateGamepadMappings(const char *mapping) {
    (void)mapping;
    return GLFW_FALSE;
}
