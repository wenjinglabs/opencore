#ifndef OPENCORE_ANVIL_INFLATE_SHIM_H
#define OPENCORE_ANVIL_INFLATE_SHIM_H
#include <stddef.h>
#include <stdint.h>
#define AI_MAX_INPUT ((size_t)255 * 4096 - 5)
#define AI_MAX_OUTPUT ((size_t)8 * 1024 * 1024)
#define AI_STEP_MAX ((size_t)16 * 1024)
enum ai_status {
    AI_OPEN_OK = 0, AI_MORE = 1, AI_DONE = 2,
    AI_BAD_INPUT = -1, AI_INPUT_LIMIT = -2, AI_OUTPUT_LIMIT = -3,
    AI_UNSUPPORTED = -4, AI_NO_MEMORY = -5, AI_INIT_ERROR = -6,
    AI_INVALID_STREAM = -7, AI_TRUNCATED = -8, AI_TRAILING = -9,
    AI_DICTIONARY = -10, AI_BAD_ARGUMENT = -11
};
/* open borrows immutable input for the complete lifetime of the opaque
 * state; step borrows output only for that call; close once. No output
 * count is valid on a failure. The caller uses AI_DONE as sole success. */
int ai_open(uint32_t codec, const uint8_t *input, size_t len,
            size_t limit, void **out_state);
int ai_step(void *state, uint8_t *output, size_t cap, size_t *written);
void ai_close(void *state);
#endif
