#ifndef COLD_OWNER_H
#define COLD_OWNER_H
#include <stddef.h>
#include <stdint.h>
#define COLD_OWNER_REPORT_CAP 65536u
/* Owned distinct writable dst[capacity], aligned length. Exact cap.
 * No retained pointers; status 0=full JSON, 1=profile, 2=busy,
 * 3=oracle/internal fail, 4=buffer; length zero on valid-buffer failure.
 */
int32_t cold_owner_run(uint32_t profile,uint8_t *dst,size_t capacity,size_t *length);
#endif
