/* SDL3 controller subset. Opaque handles contain the connection ID, never an
 * Android device identifier. Old handles cannot address a reconnected pad. */
#include "gamepads.h"
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>

static const uint8_t to_android[] = {0,1,2,3,6,8,7,9,10,4,5,11,13,14,12};
static const uint8_t to_sdl[] = {0,1,2,3,9,10,4,6,5,7,8,11,14,12,13};
static atomic_bool game_events = true, joy_events = true;

typedef struct IdList {
    uint32_t ids[OC_PADS + 1];
    struct IdList *next;
} IdList;
typedef struct {
    uint32_t id, game_refs, joy_refs;
} Handle;
static Handle opened[OC_PADS];
static IdList *lists;
static pthread_mutex_t mutex = PTHREAD_MUTEX_INITIALIZER;

static uint32_t *enumerate(int *count) {
    if (count) *count = 0;
    IdList *result = malloc(sizeof(*result));
    if (!result) return NULL;
    int n = oc_pad_list(result->ids);
    if (count) *count = n;
    pthread_mutex_lock(&mutex);
    result->next = lists;
    lists = result;
    pthread_mutex_unlock(&mutex);
    return result->ids;
}

bool oc_sdl_free_pad_ids(void *mem) {
    if (!mem) return false;
    pthread_mutex_lock(&mutex);
    IdList **link = &lists;
    while (*link && (*link)->ids != mem) link = &(*link)->next;
    IdList *item = *link;
    if (item) *link = item->next;
    pthread_mutex_unlock(&mutex);
    if (!item) return false;
    free(item);
    return true;
}

static int slot(uint32_t id) { return (id - 1u) % OC_PADS; }
static uint32_t uid(void *p) {
    uintptr_t v = (uintptr_t)p;
    return v <= UINT32_MAX ? (uint32_t)v : 0;
}
static bool read_pad(uint32_t id, OcPad *pad) {
    return id && oc_pad_get(slot(id), pad) && pad->id == id;
}

static void *handle(uint32_t id, bool game, int delta) {
    OcPad pad;
    if (!read_pad(id, &pad)) return NULL;
    pthread_mutex_lock(&mutex);
    Handle *h = &opened[slot(id)];
    if (h->id != id) *h = (Handle){id, 0, 0};
    uint32_t *ref = game ? &h->game_refs : &h->joy_refs;
    if (delta > 0) ++*ref;
    if (delta < 0 && *ref) --*ref;
    bool active = *ref || (!game && h->game_refs);
    pthread_mutex_unlock(&mutex);
    return active ? (void *)(uintptr_t)id : NULL;
}

uint32_t *SDL_GetGamepads(int *count) { return enumerate(count); }
uint32_t *SDL_GetJoysticks(int *count) { return enumerate(count); }
bool SDL_HasGamepad(void) { uint32_t ids[OC_PADS + 1]; return oc_pad_list(ids) > 0; }
bool SDL_HasJoystick(void) { return SDL_HasGamepad(); }
bool SDL_IsGamepad(uint32_t id) { OcPad pad; return read_pad(id, &pad); }
void *SDL_OpenGamepad(uint32_t id) { return handle(id, true, 1); }
void *SDL_OpenJoystick(uint32_t id) { return handle(id, false, 1); }
void SDL_CloseGamepad(void *p) { handle(uid(p), true, -1); }
void SDL_CloseJoystick(void *p) { handle(uid(p), false, -1); }
void *SDL_GetGamepadFromID(uint32_t id) { return handle(id, true, 0); }
void *SDL_GetJoystickFromID(uint32_t id) { return handle(id, false, 0); }
void *SDL_GetGamepadJoystick(void *p) { return SDL_GetJoystickFromID(uid(p)); }
bool SDL_GamepadConnected(void *p) { return SDL_GetGamepadFromID(uid(p)) != NULL; }
bool SDL_JoystickConnected(void *p) { return SDL_GetJoystickFromID(uid(p)) != NULL; }
uint32_t SDL_GetGamepadID(void *p) { return SDL_GamepadConnected(p) ? uid(p) : 0; }
uint32_t SDL_GetJoystickID(void *p) { return SDL_JoystickConnected(p) ? uid(p) : 0; }
const char *SDL_GetGamepadNameForID(uint32_t id) { return SDL_IsGamepad(id) ? "Android Standard Gamepad" : NULL; }
const char *SDL_GetJoystickNameForID(uint32_t id) { return SDL_GetGamepadNameForID(id); }
const char *SDL_GetGamepadName(void *p) { return SDL_GetGamepadNameForID(SDL_GetGamepadID(p)); }
const char *SDL_GetJoystickName(void *p) { return SDL_GetGamepadNameForID(SDL_GetJoystickID(p)); }
int SDL_GetGamepadPlayerIndexForID(uint32_t id) { return SDL_IsGamepad(id) ? slot(id) : -1; }
int SDL_GetJoystickPlayerIndexForID(uint32_t id) { return SDL_GetGamepadPlayerIndexForID(id); }
int SDL_GetGamepadPlayerIndex(void *p) { return SDL_GetGamepadPlayerIndexForID(SDL_GetGamepadID(p)); }
int SDL_GetJoystickPlayerIndex(void *p) { return SDL_GetJoystickPlayerIndexForID(SDL_GetJoystickID(p)); }
void *SDL_GetGamepadFromPlayerIndex(int i) { OcPad pad; return oc_pad_get(i, &pad) ? SDL_GetGamepadFromID(pad.id) : NULL; }
void *SDL_GetJoystickFromPlayerIndex(int i) { OcPad pad; return oc_pad_get(i, &pad) ? SDL_GetJoystickFromID(pad.id) : NULL; }
int SDL_GetGamepadTypeForID(uint32_t id) { return SDL_IsGamepad(id) ? 1 : 0; }
int SDL_GetJoystickTypeForID(uint32_t id) { return SDL_GetGamepadTypeForID(id); }
int SDL_GetGamepadType(void *p) { return SDL_GetGamepadTypeForID(SDL_GetGamepadID(p)); }
int SDL_GetJoystickType(void *p) { return SDL_GetJoystickTypeForID(SDL_GetJoystickID(p)); }
int SDL_GetRealGamepadTypeForID(uint32_t id) { return SDL_GetGamepadTypeForID(id); }
int SDL_GetRealGamepadType(void *p) { return SDL_GetGamepadType(p); }
int SDL_GetNumJoystickAxes(void *p) { return SDL_JoystickConnected(p) ? OC_AXES : -1; }
int SDL_GetNumJoystickButtons(void *p) { return SDL_JoystickConnected(p) ? OC_BUTTONS : -1; }
int SDL_GetNumJoystickHats(void *p) { return SDL_JoystickConnected(p) ? 1 : -1; }
uint8_t SDL_GetJoystickHat(void *p, int i) {
    OcPad pad;
    return i == 0 && read_pad(SDL_GetJoystickID(p), &pad) ? oc_pad_hat(pad.buttons) : 0;
}
bool SDL_GamepadHasAxis(void *p, int i) { return (unsigned)i < OC_AXES && SDL_GamepadConnected(p); }
bool SDL_GamepadHasButton(void *p, int i) { return (unsigned)i < OC_BUTTONS && SDL_GamepadConnected(p); }
static int16_t axis(uint32_t id, int i) {
    OcPad pad;
    return (unsigned)i < OC_AXES && read_pad(id, &pad) ? oc_pad_axis(i, pad.axes[i]) : 0;
}
int16_t SDL_GetGamepadAxis(void *p, int i) { return axis(SDL_GetGamepadID(p), i); }
int16_t SDL_GetJoystickAxis(void *p, int i) { return axis(SDL_GetJoystickID(p), i); }
static bool button(uint32_t id, int i) {
    OcPad pad;
    return (unsigned)i < OC_BUTTONS && read_pad(id, &pad) && ((pad.buttons >> to_android[i]) & 1);
}
bool SDL_GetGamepadButton(void *p, int i) { return button(SDL_GetGamepadID(p), i); }
bool SDL_GetJoystickButton(void *p, int i) { return button(SDL_GetJoystickID(p), i); }
void SDL_SetGamepadEventsEnabled(bool enabled) { atomic_store(&game_events, enabled); }
void SDL_SetJoystickEventsEnabled(bool enabled) { atomic_store(&joy_events, enabled); }
bool SDL_GamepadEventsEnabled(void) { return atomic_load(&game_events); }
bool SDL_JoystickEventsEnabled(void) { return atomic_load(&joy_events); }

extern int oc_sdl_event_room(void);
extern void oc_sdl_pad_event(uint32_t type, uint32_t id, int index, int value);

void oc_sdl_poll_pads(void) {
    OcPadEvent e;
    while (oc_sdl_event_room() >= 2 && oc_pad_event(true, &e)) {
        int index = e.kind == OC_BUTTON ? to_sdl[e.index] : e.index;
        const uint32_t joystick[] = {0x605, 0x606, 0x600, e.value ? 0x603 : 0x604, 0x602};
        const uint32_t gamepad[] = {0x653, 0x654, 0x650, e.value ? 0x651 : 0x652, 0};
        if (SDL_JoystickEventsEnabled()) oc_sdl_pad_event(joystick[e.kind], e.id, index, e.value);
        if (SDL_GamepadEventsEnabled() && gamepad[e.kind]) oc_sdl_pad_event(gamepad[e.kind], e.id, index, e.value);
    }
}

void SDL_UpdateGamepads(void) { oc_sdl_poll_pads(); }
void SDL_UpdateJoysticks(void) { oc_sdl_poll_pads(); }
