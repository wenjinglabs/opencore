/* NDK smoke test linked to the same x64 or arm64 shared objects as the host. */
#define GLFW_INCLUDE_NONE
#include "../third_party/glfw/glfw3.h"
#include "../gamepads.h"
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

extern uint32_t *SDL_GetGamepads(int *);
extern void *SDL_OpenGamepad(uint32_t);
extern void *SDL_GetGamepadJoystick(void *);
extern const char *SDL_GetGamepadName(void *);
extern bool SDL_GamepadConnected(void *);
extern bool SDL_GetGamepadButton(void *, int);
extern int16_t SDL_GetGamepadAxis(void *, int);
extern uint8_t SDL_GetJoystickHat(void *, int);
extern void SDL_CloseGamepad(void *);
extern void SDL_free(void *);
extern bool SDL_PollEvent(void *);

static int connects, disconnects;
static void hotplug(int slot, int event) {
    assert(slot == 0 || slot == 3);
    if (event == GLFW_CONNECTED) ++connects;
    else if (event == GLFW_DISCONNECTED) ++disconnects;
    else assert(0);
}

int main(void) {
    int count;
    uint32_t *ids = SDL_GetGamepads(&count);
    assert(count == 0 && ids && !ids[0]);
    SDL_free(ids);
    assert(!glfwGetJoystickButtons(-1, &count) && count == 0);
    assert(!glfwSetJoystickCallback(hotplug));
    OcPad test = {0, (1 << 4) | (1 << 12), {-1, 1, NAN, 2, 0, 0.5f}};
    oc_pad_update(0, &test);
    oc_pad_update(3, &(OcPad){0});
    oc_glfw_poll_pads();
    assert(connects == 2 && glfwJoystickIsGamepad(0) && glfwJoystickPresent(3));
    assert(glfwGetJoystickButtons(0, &count)[4] && count == OC_BUTTONS);
    assert(glfwGetJoystickHats(0, &count)[0] == GLFW_HAT_RIGHT && count == 1);
    GLFWgamepadstate state;
    assert(glfwGetGamepadState(0, &state));
    assert(state.axes[0] == -1 && state.axes[2] == 0 && state.axes[3] == 1);
    assert(state.axes[4] == -1 && state.axes[5] == 0);
    ids = SDL_GetGamepads(&count);
    assert(count == 2 && !ids[2]);
    uint32_t id = ids[0];
    void *p = SDL_OpenGamepad(id);
    assert(p && SDL_GetGamepadName(p));
    assert(SDL_GetGamepadButton(p, 9) && SDL_GetGamepadButton(p, 14));
    assert(!SDL_GetGamepadButton(p, 4) && !SDL_GetGamepadButton(p, 15));
    assert(SDL_GetGamepadAxis(p, 0) == -32768 && SDL_GetGamepadAxis(p, 1) == 32767);
    assert(SDL_GetGamepadAxis(p, 4) == 0 && SDL_GetGamepadAxis(p, 5) == 16383);
    assert(SDL_GetJoystickHat(SDL_GetGamepadJoystick(p), 0) == 2);
    SDL_free(ids);
    test.buttons |= 1;
    oc_pad_update(0, &test);
    test.buttons &= ~1;
    oc_pad_update(0, &test);
    int added = 0, pressed = 0, released = 0, triggers = 0;
    uint8_t event[256];
    while (SDL_PollEvent(event)) {
        uint32_t type, which;
        int16_t value;
        memcpy(&type, event, 4);
        memcpy(&which, event + 16, 4);
        memcpy(&value, event + 24, 2);
        if (type == 0x653) ++added;
        if (which != id) continue;
        if (type == 0x651 && event[20] == 0 && event[21]) ++pressed;
        if (type == 0x652 && event[20] == 0 && !event[21]) ++released;
        if (type == 0x650 && event[20] == 5 && value == 16383) ++triggers;
    }
    assert(added == 2 && pressed == 1 && released == 1 && triggers == 1);
    for (int i = 0; i < OC_BUTTONS; ++i) {
        static const int expected[] = {0,1,2,3,9,10,4,6,5,7,8,11,14,12,13};
        test.buttons = 1 << i;
        oc_pad_update(0, &test);
        for (int j = 0; j < OC_BUTTONS; ++j) assert(SDL_GetGamepadButton(p, j) == (expected[i] == j));
    }
    glfwSetJoystickUserPointer(0, &state);
    assert(glfwGetJoystickUserPointer(0) == &state);
    oc_pad_update(0, NULL);
    assert(!SDL_GamepadConnected(p) && !glfwJoystickPresent(0));
    oc_pad_update(0, &test);
    SDL_CloseGamepad(p);
    assert(!SDL_OpenGamepad(id) && !SDL_GamepadConnected(p));
    oc_glfw_poll_pads();
    assert(disconnects == 1 && connects == 3 && !glfwGetJoystickUserPointer(0));
    printf("PASS controllers=2 SDL3/GLFW buttons=15 axes=6 hotplug/hat/stale handles/fast tap/event ABI\n");
    return 0;
}
