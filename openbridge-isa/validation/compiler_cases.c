// SPDX-License-Identifier: Apache-2.0
// Compile these leaves independently for both targets and extract their bytes.
#include <stdint.h>

uint64_t leaf_0(uint64_t x, uint64_t y) {
    return x < y ? x : y;
}

uint64_t leaf_1(uint64_t x, uint64_t y) {
    return x > y ? x : y;
}

// Flipping the high bit maps two's-complement signed order to unsigned order.
#define SIGN_BIT (UINT64_C(1) << 63)

uint64_t leaf_2(uint64_t x, uint64_t y) {
    return (x ^ SIGN_BIT) < (y ^ SIGN_BIT) ? x : y;
}

uint64_t leaf_3(uint64_t x, uint64_t y) {
    return (x ^ SIGN_BIT) > (y ^ SIGN_BIT) ? x : y;
}

uint64_t leaf_4(uint64_t x, uint64_t y) {
    return x ? x : y;
}

uint64_t leaf_5(uint64_t x, uint64_t y) {
    return x == y ? x : 0;
}

uint64_t leaf_6(uint64_t x, uint64_t y) {
    return x != y ? x : 0;
}

uint64_t leaf_7(uint64_t x, uint64_t y) {
    (void)y;
    // Unsigned negation keeps the magnitude of INT64_MIN representable.
    return (x & SIGN_BIT) ? UINT64_C(0) - x : x;
}
