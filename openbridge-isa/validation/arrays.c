// SPDX-License-Identifier: Apache-2.0
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#include "array_tables.h"

#define LENGTH(a) (sizeof(a) / sizeof((a)[0]))

static uint64_t ror(uint64_t x, unsigned n) {
    return (x >> n) | (x << (64 - n));  // All counts are in 1..63.
}

static uint64_t expected(unsigned op, uint64_t *p, size_t n, uint64_t seed) {
    uint64_t acc = seed;
    for (size_t i = 0; i < n; ++i) {
        uint64_t v = p[i];
        switch (op) {
        case CASE_SUM:        acc += v; break;
        case CASE_PRODUCT:    acc *= v; break;
        case CASE_DIFFERENCE: acc -= v; break;
        case CASE_ALL_BITS:   acc &= v; break;
        case CASE_ANY_BITS:   acc |= v; break;
        case CASE_PARITY:     acc ^= v; break;
        case CASE_PREFIX:     acc += v; p[i] = acc; break;
        case CASE_MAP:        p[i] = ror(v ^ seed, 1); acc += p[i]; break;
        case CASE_LAST:       acc = v; break;
        case CASE_FILL:       p[i] = seed; acc ^= v; break;
        case CASE_RELOAD:     p[i] = v + acc; acc = p[i] ^ seed; break;
        case CASE_MIX:        p[i] = ror(acc * v, 63); acc = (v - seed) ^ p[i]; break;
        case CASE_MASK:       p[i] = v & (seed | acc); acc += p[i]; break;
        case CASE_SQUARE:     acc -= v * v; break;
        case CASE_LIVE_FIVE:
            acc += ror(v, 1) - ror(v, 2) + ror(v, 3) - ror(v, 4) + ror(v, 5);
            p[i] = acc;
            break;
        case CASE_SHORT:
        case CASE_FORWARD_NEAR:
        case CASE_BOTH_NEAR:
            for (unsigned j = 0; j < 18; ++j)
                acc = (acc ^ v) + seed;
            if (op == CASE_SHORT)
                acc = ror(acc + v, 7);
            else if (op == CASE_FORWARD_NEAR)
                acc = ror(acc * v, 7);
            else
                acc = ror((acc + v) ^ seed, 1);
            break;
        default:
            if (op < CASE_ROR_1 || op > CASE_ROR_63)
                abort();
            acc = ror(acc ^ v, op - CASE_ROR_1 + 1);
        }
    }
    return acc;
}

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
    static const size_t lengths[] = {0, 1, 2, 3, 7, 8, 15, 16, 31, 64, 127, 255, 512};
    const unsigned pairs = LENGTH(edge) * LENGTH(edge);
    const unsigned fixed = pairs * LENGTH(lengths);
    long page = sysconf(_SC_PAGESIZE);
    if (page < 4096) {
        puts("FAIL unsupported page size");
        return 1;
    }
    // Three independent writable pages, with inaccessible pages between and
    // around them. Compare the *entire* pages, including unused canary words.
    unsigned char *base = mmap(NULL, 7 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (base == MAP_FAILED ||
        mprotect(base + page, page, PROT_READ | PROT_WRITE) ||
        mprotect(base + 3 * page, page, PROT_READ | PROT_WRITE) ||
        mprotect(base + 5 * page, page, PROT_READ | PROT_WRITE)) {
        perror("FAIL guard pages");
        return 1;
    }
    uint64_t *ref = (uint64_t *)(base + page);
    uint64_t *native = (uint64_t *)(base + 3 * page);
    uint64_t *ob = (uint64_t *)(base + 5 * page);
    const size_t words = page / sizeof(*ref);
    uint64_t fingerprint = 0;
    unsigned comparisons = 0;
    for (unsigned op = 0; op < LENGTH(cases); ++op) {
        for (unsigned j = 0; j < fixed + 192; ++j) {
            size_t n = j < fixed ? lengths[j / pairs] : 1 + next_input() % 512;
            uint64_t seed = j < fixed ? edge[j % LENGTH(edge)] : next_input();
            // Flush left, flush right or surrounded by canaries on both sides.
            size_t start = j % 3 == 0 ? 0 : j % 3 == 1 ? words - n : (words - n) / 2;
            memset(ref, 0xa5 ^ j, page);
            for (size_t i = 0; i < n; ++i)
                ref[start + i] = j < fixed ? edge[(j / LENGTH(edge) + i) % LENGTH(edge)]
                                           : next_input();
            memcpy(native, ref, page);
            memcpy(ob, ref, page);
            uint64_t want = expected(op, n ? ref + start : NULL, n, seed);
            uint64_t got = cases[op].native(n ? native + start : NULL, n, seed);
            uint64_t translated = cases[op].ob(n ? ob + start : NULL, n, seed);
            if (want != got || want != translated ||
                memcmp(ref, native, page) || memcmp(ref, ob, page)) {
                // The VM monitor stops on the first line beginning with FAIL.
                for (size_t k = 0; k < words; ++k) {
                    if (ref[k] != native[k] || ref[k] != ob[k]) {
                        printf("word=%zu ref=%" PRIx64 " native=%" PRIx64 " translated=%" PRIx64 "\n",
                               k, ref[k], native[k], ob[k]);
                        break;
                    }
                }
                printf("FAIL %s trial=%u n=%zu seed=%" PRIx64 " start=%zu ref=%" PRIx64
                       " native=%" PRIx64 " translated=%" PRIx64 "\n",
                       cases[op].name, j, n, seed, start, want, got, translated);
                fflush(stdout);
                return 1;
            }
            fingerprint = (fingerprint * 131) ^ translated;
            for (size_t i = 0; i < n; ++i)
                fingerprint = (fingerprint * 131) ^ ob[start + i];
            ++comparisons;
        }
    }
    munmap(base, 7 * page);
    printf("comparisons=%u fingerprint=%016" PRIx64 "\n", comparisons, fingerprint);
    puts("PASS");
    fflush(stdout);
    return 0;
}
