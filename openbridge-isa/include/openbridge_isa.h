// SPDX-License-Identifier: Apache-2.0
#ifndef OPENBRIDGE_ISA_H
#define OPENBRIDGE_ISA_H

#include <stddef.h>
#include <stdint.h>

#define OB_ISA_X64 62
#define OB_ISA_ARM64 183
#define OB_ISA_MAX_INPUT 4096
#define OB_ISA_MAX_OUTPUT 9216

#ifdef __cplusplus
extern "C" {
#endif

/* Source uses ELF e_machine values. The target is the other ISA.
 * Input and output must be valid, non-overlapping buffers for the call.
 * Returns the number of output bytes, or a negative value on failure.
 * Failure leaves the output unchanged. No buffer is retained or executed. */
int32_t ob_isa_translate(uint32_t source, const uint8_t *input, size_t len,
                         uint8_t *output, size_t capacity);

/* Explicit array ABI: uint64_t f(uint64_t *data, size_t count, uint64_t seed).
 * Same buffer contract as ob_isa_translate. No array pointers are passed
 * here. A caller of the generated function must supply count valid elements. */
int32_t ob_isa_translate_array(uint32_t source, const uint8_t *input, size_t len,
                               uint8_t *output, size_t capacity);

#ifdef __cplusplus
}
#endif
#endif
