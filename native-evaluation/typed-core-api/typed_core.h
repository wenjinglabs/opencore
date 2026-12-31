/* SPDX-License-Identifier: Apache-2.0
 * Pointer-free typed core control ABI v1. No function accepts a foreign pointer.
 * These structs are passed by value; use the matching platform C ABI.
 */
#ifndef OPENCORE_TYPED_CORE_H
#define OPENCORE_TYPED_CORE_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

enum {
    TC_OK=0, TC_MISSING=1, TC_COORDINATE=2, TC_ORIGIN=3,
    TC_SECTION_BUDGET=4, TC_DENSE_BUDGET=5, TC_DUPLICATE=6,
    TC_ALLOCATION=7, TC_MCSR=8, TC_LENGTH=9, TC_HEADER=10,
    TC_CHECKSUM=11, TC_ORDER=12, TC_STATE=13, TC_TAG=14, TC_NONCANONICAL=15,
    TC_UNSUPPORTED=16, TC_INVALID_MODE=17, TC_NO_MESH=18, TC_RANGE=19,
    TC_NO_HANDLE=20, TC_HANDLE_LIMIT=21, TC_BUSY=22, TC_NO_TRANSFER=23,
    TC_INCOMPLETE=24, TC_INVALID_ARGUMENT=25, TC_INTERNAL=26, TC_TRANSFER_BUDGET=27
};
enum { TC_UPLOAD_MCSR=1, TC_UPLOAD_SNAPSHOT=2 };
enum { TC_MESH_UNIT=0, TC_MESH_GREEDY=1 };
typedef struct { int32_t status; uint32_t reserved; uint64_t value; } tc_reply;
typedef struct { uint32_t len,reserved; uint8_t data[64]; } tc_input_chunk;
typedef struct { int32_t status; uint32_t len; uint8_t data[64]; } tc_output_chunk;
typedef struct {
    int32_t status; uint32_t quad_count,deferred_count,unsupported_state;
    int32_t local[3]; uint32_t reserved;
} tc_mesh_reply;
typedef struct {
    int32_t status; uint32_t reserved;
    uint64_t sections,dense_sections,payload_bytes,metadata_capacity_bytes,peak_resident_backing_bytes;
} tc_memory_reply;

uint32_t tc_abi_version(void);
uint64_t tc_staged_limit(void);
tc_reply tc_total_staged_bytes(void);
tc_reply tc_staged_bytes(uint64_t handle);
tc_reply tc_new(uint32_t section_limit,uint32_t dense_limit);
tc_reply tc_free(uint64_t handle);
tc_reply tc_revision(uint64_t handle);
tc_memory_reply tc_memory(uint64_t handle);
tc_reply tc_get(uint64_t handle,int32_t x,int32_t y,int32_t z);
tc_reply tc_insert_uniform(uint64_t handle,int32_t x,int32_t y,int32_t z,uint32_t state);
tc_reply tc_edit(uint64_t handle,int32_t x,int32_t y,int32_t z,uint32_t state);
tc_reply tc_compact_uniform(uint64_t handle,int32_t x,int32_t y,int32_t z);
/* One staged transfer per handle, pending transfers block world edits.
 * Upload chunks are sequential; len 1..64, reserved=0, tail ignored.
 * A complete failed import consumes its transfer; incomplete retains it.
 */
tc_reply tc_begin_upload(uint64_t handle,uint32_t kind,uint32_t len);
tc_reply tc_upload_chunk(uint64_t handle,tc_input_chunk chunk);
tc_reply tc_finish_upload(uint64_t handle);
tc_reply tc_prepare_mcsr(uint64_t handle,int32_t x,int32_t y,int32_t z);
tc_reply tc_prepare_snapshot(uint64_t handle);
tc_output_chunk tc_read_transfer(uint64_t handle,uint32_t offset);
tc_reply tc_clear_transfer(uint64_t handle);
/* Every build request invalidates previous derived mesh even on error.
 * Unit is reference; greedy is explicit experimental option.
 * unsupported_state=UINT32_MAX when no detail; local is center-relative
 * position for TC_UNSUPPORTED. Quad scalar is little-endian packed bytes.
 */
tc_mesh_reply tc_build_mesh(uint64_t handle,int32_t x,int32_t y,int32_t z,uint32_t mode);
tc_mesh_reply tc_mesh_info(uint64_t handle);
tc_reply tc_mesh_quad(uint64_t handle,uint32_t index);
tc_output_chunk tc_mesh_chunk(uint64_t handle,uint32_t first_quad);
tc_reply tc_mesh_deferred_row(uint64_t handle,uint32_t face,uint32_t row);
#ifdef __cplusplus
}
#endif
#endif
