/* SPDX-License-Identifier: Apache-2.0 */
#include "typed_core.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
_Static_assert(sizeof(tc_reply)==16,"reply layout");
_Static_assert(sizeof(tc_input_chunk)==72,"input layout");
_Static_assert(sizeof(tc_output_chunk)==72,"output layout");
_Static_assert(sizeof(tc_mesh_reply)==32,"mesh layout");
_Static_assert(sizeof(tc_memory_reply)==48,"memory layout");
_Static_assert(offsetof(tc_reply,value)==8,"reply value");
_Static_assert(offsetof(tc_output_chunk,data)==8,"output data");
_Static_assert(offsetof(tc_mesh_reply,local)==16,"mesh local");

static uint64_t ok(tc_reply r){assert(r.status==TC_OK&&r.reserved==0);return r.value;}
static void bad(tc_reply r,int code){assert(r.status==code&&r.reserved==0&&r.value==0);}
int main(void){
    assert(tc_abi_version()==1&&ok(tc_total_staged_bytes())==0);
    uint64_t a=ok(tc_new(2,1)),b=ok(tc_new(2,1));
    bad(tc_get(a,0,0,0),TC_MISSING);
    ok(tc_insert_uniform(a,-16,0,0,0));assert(ok(tc_edit(a,-1,0,0,9))==1);
    assert(ok(tc_get(a,-1,0,0))==9);
    tc_mesh_reply m=tc_build_mesh(a,-16,0,0,TC_MESH_UNIT);
    /* Own voxel at +X,-Y,-Z exterior, all neighboring sections absent. */
    assert(m.status==TC_OK&&m.quad_count==3&&m.deferred_count==3);
    tc_output_chunk mesh=tc_mesh_chunk(a,0);assert(mesh.status==TC_OK&&mesh.len==24);
    for(unsigned i=0;i<3;i++){
        uint64_t q=ok(tc_mesh_quad(a,i));for(unsigned j=0;j<8;j++){assert(mesh.data[8*i+j]==((q>>(8*j))&255));}
    }
    assert(tc_mesh_chunk(a,3).len==0&&tc_mesh_chunk(a,4).status==TC_RANGE);
    uint64_t n=ok(tc_prepare_mcsr(a,-16,0,0));assert(n==4120);
    uint8_t bytes[4120];
    for(uint32_t i=0;i<n;){
        tc_output_chunk c=tc_read_transfer(a,i);assert(c.status==TC_OK&&c.len>0&&c.len<=64&&i+c.len<=n);
        memcpy(bytes+i,c.data,c.len);for(unsigned j=c.len;j<64;j++)assert(c.data[j]==0);
        i+=c.len;
    }
    assert(tc_read_transfer(a,(uint32_t)n).len==0);
    bad(tc_edit(a,-1,0,0,3),TC_BUSY);ok(tc_clear_transfer(a));
    ok(tc_begin_upload(b,TC_UPLOAD_MCSR,(uint32_t)n));
    bad(tc_finish_upload(b),TC_INCOMPLETE);
    for(uint32_t i=0;i<n;){
        tc_input_chunk c={0};c.len=(n-i<64)?(uint32_t)(n-i):64;
        memcpy(c.data,bytes+i,c.len);i+=c.len;assert(ok(tc_upload_chunk(b,c))==i);
    }
    ok(tc_finish_upload(b));assert(ok(tc_get(b,-1,0,0))==9);
    assert(ok(tc_prepare_mcsr(b,-16,0,0))==n);
    for(uint32_t i=0;i<n;){
        tc_output_chunk c=tc_read_transfer(b,i);assert(c.status==TC_OK&&c.len>0);
        assert(memcmp(bytes+i,c.data,c.len)==0);i+=c.len;
    }
    ok(tc_clear_transfer(b));
    ok(tc_edit(b,-1,0,0,40));m=tc_build_mesh(b,-16,0,0,TC_MESH_GREEDY);
    assert(m.status==TC_UNSUPPORTED&&m.unsupported_state==40&&m.local[0]==15&&m.local[1]==0&&m.local[2]==0);
    assert(tc_mesh_info(b).status==TC_NO_MESH);
    tc_memory_reply mem=tc_memory(b);assert(mem.status==0&&mem.sections==1&&mem.dense_sections==1&&mem.payload_bytes==4096);
    ok(tc_free(a));bad(tc_get(a,0,0,0),TC_NO_HANDLE);bad(tc_free(a),TC_NO_HANDLE);
    ok(tc_free(b));assert(ok(tc_total_staged_bytes())==0);
    puts("host C ABI layout, by-value MCSR, mesh, status, invalidation and stale handle: PASS");
    return 0;
}
