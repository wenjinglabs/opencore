// SPDX-License-Identifier: Apache-2.0
#include <inttypes.h>
#include <stdio.h>

#include "reference.h"

#define LENGTH(a) (sizeof(a) / sizeof((a)[0]))

static uint64_t next_input(void) {
    static uint64_t state = UINT64_C(0x12349876ff002985);
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return state;
}

int main(void) {
    static const uint64_t edge[] = {
        0, 1, 2, UINT64_MAX, UINT64_MAX - 1, UINT64_C(1) << 63,
        (UINT64_C(1) << 63) - 1, UINT64_C(0x5555555555555555),
    };
    const unsigned pairs = LENGTH(edge) * LENGTH(edge);
    uint64_t fingerprint = 0;
    unsigned comparisons = 0;
    for (unsigned i = 0; i < LENGTH(ob_table); ++i) {
        for (unsigned j = 0; j < pairs + 10000; ++j) {
            uint64_t x = j < pairs ? edge[j / LENGTH(edge)] : next_input();
            uint64_t y = j < pairs ? edge[j % LENGTH(edge)] : next_input();
            uint64_t ref = expected(i, x, y);
            uint64_t native = native_table[i](x, y);
            uint64_t translated = ob_table[i](x, y);
            if (ref != native || ref != translated) {
                printf("FAIL leaf_%u x=%" PRIx64 " y=%" PRIx64 " ref=%" PRIx64
                       " native=%" PRIx64 " translated=%" PRIx64 "\n",
                       i, x, y, ref, native, translated);
                fflush(stdout);
                return 1;
            }
            fingerprint = (fingerprint * 131) ^ translated;
            ++comparisons;
        }
    }
    printf("comparisons=%u fingerprint=%016" PRIx64 "\n", comparisons, fingerprint);
    puts("PASS");
    fflush(stdout);
    return 0;
}
