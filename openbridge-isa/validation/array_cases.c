// SPDX-License-Identifier: Apache-2.0
// Compile as scalar loop fixtures, or as the native reference in a Linux test.
#include <stddef.h>
#include <stdint.h>

uint64_t leaf_0(uint64_t *data, size_t count, uint64_t seed) {
    for (size_t i = 0; i < count; ++i)
        seed += data[i];
    return seed;
}

uint64_t leaf_1(uint64_t *data, size_t count, uint64_t seed) {
    for (size_t i = 0; i < count; ++i)
        seed ^= data[i];
    return seed;
}

uint64_t leaf_2(uint64_t *data, size_t count, uint64_t seed) {
    for (size_t i = 0; i < count; ++i)
        seed *= data[i];
    return seed;
}

uint64_t leaf_3(uint64_t *data, size_t count, uint64_t seed) {
    for (size_t i = 0; i < count; ++i) {
        seed += data[i];
        data[i] = seed;
    }
    return seed;
}

uint64_t leaf_4(uint64_t *data, size_t count, uint64_t seed) {
    for (size_t i = 0; i < count; ++i)
        data[i] += seed;
    return seed;
}

uint64_t leaf_5(uint64_t *data, size_t count, uint64_t seed) {
    for (size_t i = 0; i < count; ++i)
        data[i] = data[i] * 3 + seed;
    return seed;
}

#ifdef CHECK_ARRAYS
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

typedef uint64_t kernel(uint64_t *, size_t, uint64_t);
extern kernel O2_0, O2_1, O2_2, O2_3, O2_4, O2_5;
extern kernel Os_0, Os_1, Os_2, Os_3, Os_4, Os_5;
static kernel *const native[] = {leaf_0, leaf_1, leaf_2, leaf_3, leaf_4, leaf_5};
static kernel *const translated[][6] = {
    {O2_0, O2_1, O2_2, O2_3, O2_4, O2_5},
    {Os_0, Os_1, Os_2, Os_3, Os_4, Os_5},
};

#define LENGTH(a) (sizeof(a) / sizeof((a)[0]))

static uint64_t next_input(void) {
    static uint64_t state = UINT64_C(0x12349876ff002985);
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return state;
}

int main(void) {
    enum { CAPACITY = 257 };
    static const size_t lengths[] = {0, 0, 1, 2, 3, 16, 127, CAPACITY};
    static const uint64_t edge[] = {
        0, 1, 2, UINT64_MAX, UINT64_MAX - 1, UINT64_C(1) << 63,
        (UINT64_C(1) << 63) - 1, UINT64_C(0x5555555555555555),
    };
    const unsigned pairs = LENGTH(lengths) * LENGTH(edge);
    uint64_t fingerprint = 0;
    unsigned comparisons = 0;
    for (unsigned i = 0; i < LENGTH(native); ++i) {
        for (unsigned j = 0; j < pairs + 1024; ++j) {
            size_t count = j < pairs ? lengths[j % LENGTH(lengths)] : next_input() % (CAPACITY + 1);
            uint64_t seed = j < pairs ? edge[j / LENGTH(lengths)] : next_input();
            // The two empty cases use a null pointer and a valid buffer.
            int use_null = count == 0 && j % LENGTH(lengths) == 0;
            uint64_t input[CAPACITY + 2], expected[CAPACITY + 2], actual[CAPACITY + 2];
            for (size_t k = 0; k < LENGTH(input); ++k)
                input[k] = j < pairs ? edge[(j + k) % LENGTH(edge)] : next_input();
            // Keep long random products from always becoming zero modulo 2^64.
            if (j >= pairs && j % 2)
                for (size_t k = 1; k <= count; ++k)
                    input[k] |= 1;
            // Check both adjacent canaries and the entire unused suffix.
            input[0] = UINT64_C(0xbead0123456789ab);
            input[count + 1] = UINT64_C(0xcdef01234567feed);
            memcpy(expected, input, sizeof(input));
            uint64_t ref = native[i](use_null ? NULL : expected + 1, count, seed);
            for (unsigned opt = 0; opt < LENGTH(translated); ++opt) {
                memcpy(actual, input, sizeof(input));
                uint64_t result = translated[opt][i](use_null ? NULL : actual + 1, count, seed);
                if (result != ref || memcmp(actual, expected, sizeof(input)) != 0) {
                    printf("FAIL leaf_%u -%s case=%u count=%zu seed=%" PRIx64
                           " native=%" PRIx64 " translated=%" PRIx64 "\n",
                           i, opt ? "Os" : "O2", j, count, seed, ref, result);
                    for (size_t k = 0; k < LENGTH(input); ++k) {
                        if (actual[k] != expected[k]) {
                            printf("buffer[%zu] native=%" PRIx64 " translated=%" PRIx64 "\n",
                                   k, expected[k], actual[k]);
                            break;
                        }
                    }
                    fflush(stdout);
                    return 1;
                }
                fingerprint = (fingerprint * 131) ^ result;
                for (size_t k = 1; k <= count; ++k)
                    fingerprint = (fingerprint * 131) ^ actual[k];
                ++comparisons;
            }
        }
    }
    printf("comparisons=%u fingerprint=%016" PRIx64 "\n", comparisons, fingerprint);
    puts("PASS");
    fflush(stdout);
    return 0;
}
#endif
