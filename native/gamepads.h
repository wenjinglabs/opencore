/* Normalized Android gamepad snapshots shared by the GLFW and SDL3 adapters. */
#ifndef OC_GAMEPADS_H
#define OC_GAMEPADS_H

#include <stdbool.h>
#include <stdint.h>

enum { OC_PADS = 8, OC_AXES = 6, OC_BUTTONS = 15 };
typedef struct {
    uint32_t id; /* zero if absent; changes on each reconnect */
    uint16_t buttons; /* GLFW standard layout */
    float axes[OC_AXES]; /* stick XY, stick XY, left/right pressure in [0,1] */
} OcPad;
enum { OC_ADDED, OC_REMOVED, OC_AXIS, OC_BUTTON, OC_HAT };
typedef struct {
    uint32_t id;
    int kind, index, value;
} OcPadEvent;

void oc_pad_update(int slot, const OcPad *snapshot);
bool oc_pad_get(int slot, OcPad *out);
int oc_pad_list(uint32_t *ids);
bool oc_pad_event(bool for_sdl, OcPadEvent *out);
int16_t oc_pad_axis(int index, float value);
uint8_t oc_pad_hat(uint16_t buttons);
void oc_glfw_poll_pads(void);
void oc_sdl_poll_pads(void);
bool oc_sdl_free_pad_ids(void *mem);

#endif
