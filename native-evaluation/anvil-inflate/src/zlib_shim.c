/* Minimal ABI adapter to installed zlib; no custom codec implementation.
 * Opaque state keeps z_stream layout on the C side. Strict single stream.
 */
#include "zlib_shim.h"
#include <limits.h>
#include <stdlib.h>
#include <zlib.h>

typedef struct {
    z_stream z;
    size_t limit;
    size_t total;
    int terminal;
} ai_state;

int ai_open(uint32_t codec, const uint8_t *input, size_t len,
            size_t limit, void **out_state) {
    if (out_state == NULL) return AI_BAD_ARGUMENT;
    *out_state = NULL;
    if (input == NULL || len == 0) return AI_BAD_INPUT;
    if (len > AI_MAX_INPUT || len > UINT_MAX) return AI_INPUT_LIMIT;
    if (limit > AI_MAX_OUTPUT) return AI_OUTPUT_LIMIT;
    /* Do not use auto header detection: codec flags must match the stream. */
    int window = codec == 2 ? MAX_WBITS : codec == 1 ? MAX_WBITS + 16 : 0;
    if (window == 0) return AI_UNSUPPORTED;
    ai_state *s = (ai_state *)calloc(1, sizeof(*s));
    if (s == NULL) return AI_NO_MEMORY;
    int rc = inflateInit2(&s->z, window);
    if (rc != Z_OK) {
        free(s);
        return rc == Z_MEM_ERROR ? AI_NO_MEMORY : AI_INIT_ERROR;
    }
    /* zlib's inflate does not write next_in bytes. The Rust caller keeps
     * this input immutably borrowed until ai_close. */
    s->z.next_in = (Bytef *)input;
    s->z.avail_in = (uInt)len;
    s->limit = limit;
    *out_state = s;
    return AI_OPEN_OK;
}

static int fail(ai_state *s, int rc) {
    s->terminal = 1;
    return rc;
}

int ai_step(void *state, uint8_t *output, size_t cap, size_t *written) {
    if (written == NULL) return AI_BAD_ARGUMENT;
    *written = 0;
    if (state == NULL) return AI_BAD_ARGUMENT;
    ai_state *s = (ai_state *)state;
    if (s->terminal || output == NULL || cap == 0 || cap > AI_STEP_MAX ||
        cap > UINT_MAX || s->total > s->limit) return AI_BAD_ARGUMENT;
    size_t remaining = s->limit - s->total;
    /* Permit one sentinel byte past remaining to distinguish exact-limit
     * stream-end/trailer from a stream producing one more output byte.
     * Sentinel output is never returned to the caller on overflow. */
    if (cap > remaining + 1) return fail(s, AI_BAD_ARGUMENT);
    uInt before_in = s->z.avail_in;
    s->z.next_out = (Bytef *)output;
    s->z.avail_out = (uInt)cap;
    int rc = inflate(&s->z, Z_NO_FLUSH);
    if ((size_t)s->z.avail_out > cap || s->z.avail_in > before_in) {
        s->z.next_out = Z_NULL; s->z.avail_out = 0;
        return fail(s, AI_BAD_ARGUMENT);
    }
    size_t made = cap - (size_t)s->z.avail_out;
    /* Do not retain the caller's stack/output pointer between calls. */
    s->z.next_out = Z_NULL;
    s->z.avail_out = 0;
    if (made > remaining) return fail(s, AI_OUTPUT_LIMIT);
    if (rc == Z_STREAM_END) {
        if (s->z.avail_in != 0) return fail(s, AI_TRAILING);
        s->total += made;
        s->terminal = 1;
        *written = made;
        return AI_DONE;
    }
    if (rc == Z_NEED_DICT) return fail(s, AI_DICTIONARY);
    if (rc == Z_DATA_ERROR) return fail(s, AI_INVALID_STREAM);
    if (rc == Z_MEM_ERROR) return fail(s, AI_NO_MEMORY);
    if (rc != Z_OK && rc != Z_BUF_ERROR) return fail(s, AI_INVALID_STREAM);
    /* No-progress / no-end cannot spin forever. A progressing MORE can
     * occur with buffered input or output. Total consumed and produced are
     * bounded, so every successful MORE advances the finite budget. */
    if (made == 0 && before_in == s->z.avail_in) {
        return fail(s, s->z.avail_in == 0 ? AI_TRUNCATED : AI_INVALID_STREAM);
    }
    if (rc == Z_BUF_ERROR) return fail(s, s->z.avail_in == 0 ? AI_TRUNCATED : AI_INVALID_STREAM);
    s->total += made;
    *written = made;
    return AI_MORE;
}

void ai_close(void *state) {
    if (state != NULL) {
        ai_state *s = (ai_state *)state;
        inflateEnd(&s->z);
        free(s);
    }
}
