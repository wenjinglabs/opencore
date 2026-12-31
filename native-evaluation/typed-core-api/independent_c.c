/* SPDX-License-Identifier: Apache-2.0 */
#include "typed_core.h"
#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
_Static_assert(sizeof(tc_reply)==16,"reply");
_Static_assert(offsetof(tc_reply,value)==8,"reply offset");
_Static_assert(sizeof(tc_input_chunk)==72 && offsetof(tc_input_chunk,data)==8,"input");
_Static_assert(sizeof(tc_output_chunk)==72 && offsetof(tc_output_chunk,data)==8,"output");
_Static_assert(sizeof(tc_mesh_reply)==32 && offsetof(tc_mesh_reply,local)==16,"mesh");
_Static_assert(sizeof(tc_memory_reply)==48 && offsetof(tc_memory_reply,payload_bytes)==24,"memory");
static unsigned checks;
static uint64_t ok(tc_reply r){assert(r.status==TC_OK&&r.reserved==0);checks++;return r.value;}
static void err(tc_reply r,int s){assert(r.status==s&&r.reserved==0&&r.value==0);checks++;}
static void put32(uint8_t *p,uint32_t n){for(int i=0;i<4;i++)p[i]=(uint8_t)(n>>(8*i));}
static uint32_t crc(const uint8_t *p,size_t n){uint32_t s=~0u;for(size_t i=0;i<n;i++){s^=p[i];for(int j=0;j<8;j++)s=(s>>1)^((s&1)?0xedb88320u:0u);}return ~s;}
static void fix(uint8_t *p,size_t n){put32(p+n-4,crc(p,n-4));}
static void upload(uint64_t h,uint32_t kind,const uint8_t *p,uint32_t n){
 assert(ok(tc_begin_upload(h,kind,n))==n);
 err(tc_finish_upload(h),TC_INCOMPLETE);
 uint64_t reserve=ok(tc_staged_bytes(h));
 tc_input_chunk bad={.len=0,.reserved=0};err(tc_upload_chunk(h,bad),TC_INVALID_ARGUMENT);
 bad.len=65;err(tc_upload_chunk(h,bad),TC_INVALID_ARGUMENT);
 bad.len=1;bad.reserved=1;err(tc_upload_chunk(h,bad),TC_INVALID_ARGUMENT);
 assert(ok(tc_staged_bytes(h))==reserve);
 for(uint32_t i=0;i<n;){
   uint32_t len=(i%63)+1;if(len>n-i)len=n-i;
   tc_input_chunk c={.len=len,.reserved=0};memset(c.data,0xa5,sizeof(c.data));memcpy(c.data,p+i,len);i+=len;
   assert(ok(tc_upload_chunk(h,c))==i);
 }
 bad.reserved=0;err(tc_upload_chunk(h,bad),TC_LENGTH);
}
static uint8_t *download(uint64_t h,size_t n){
 uint8_t *p=malloc(n?n:1);assert(p);
 for(size_t i=0;i<n;){
    tc_output_chunk x=tc_read_transfer(h,(uint32_t)i);assert(x.status==0);
    size_t len=n-i<64?n-i:64;assert(x.len==len);
    for(size_t k=len;k<64;k++)assert(x.data[k]==0);
    memcpy(p+i,x.data,len);i+=len;checks++;
 }
 tc_output_chunk e=tc_read_transfer(h,n);assert(e.status==0&&e.len==0);for(int k=0;k<64;k++)assert(e.data[k]==0);
 e=tc_read_transfer(h,n+1);assert(e.status==TC_RANGE&&e.len==0);for(int k=0;k<64;k++)assert(e.data[k]==0);
 assert(ok(tc_clear_transfer(h))==1);assert(ok(tc_clear_transfer(h))==0);
 return p;
}
struct task{uint64_t good,stale;};
static void *worker(void *raw){
 struct task *t=raw;
 for(int i=0;i<20000;i++){
  tc_reply r=tc_get(t->good,0,0,0);assert(r.status==0&&r.value<72);
  r=tc_edit(t->good,0,0,0,(uint32_t)(i%72));assert(r.status==0&&r.value<=1);
  r=tc_get(t->stale,0,0,0);assert(r.status==TC_NO_HANDLE&&r.value==0);
 }
 return 0;
}
int main(void){
 assert(tc_abi_version()==1&&tc_staged_limit()==32u*1024u*1024u);
 err(tc_new(4097,0),TC_SECTION_BUDGET);err(tc_new(1,2),TC_DENSE_BUDGET);
 err(tc_free(0),TC_NO_HANDLE);err(tc_get(UINT64_MAX,0,0,0),TC_NO_HANDLE);
 uint64_t h[4];for(int i=0;i<4;i++){h[i]=ok(tc_new(4096,4096));for(int j=0;j<i;j++)assert(h[i]!=h[j]);}
 err(tc_new(0,0),TC_HANDLE_LIMIT);
 const uint32_t max=16+4096*(13+4096);
 assert(ok(tc_begin_upload(h[0],TC_UPLOAD_SNAPSHOT,max))==max);
 uint64_t first=ok(tc_staged_bytes(h[0]));assert(first>=max);
 uint32_t rest=(uint32_t)(tc_staged_limit()-first);assert(rest>=16&&rest<=max);
 assert(ok(tc_begin_upload(h[1],TC_UPLOAD_SNAPSHOT,rest))==rest);
 assert(ok(tc_total_staged_bytes())==tc_staged_limit());
 err(tc_begin_upload(h[2],TC_UPLOAD_MCSR,4120),TC_TRANSFER_BUDGET);
 err(tc_prepare_snapshot(h[3]),TC_TRANSFER_BUDGET);
 err(tc_insert_uniform(h[0],0,0,0,0),TC_BUSY);
 err(tc_finish_upload(h[0]),TC_INCOMPLETE);
 assert(ok(tc_clear_transfer(h[1]))==1);
 assert(ok(tc_total_staged_bytes())==first);
 ok(tc_free(h[0]));assert(ok(tc_total_staged_bytes())==0);
 uint64_t stale=h[0];h[0]=ok(tc_new(4,2));assert(h[0]!=stale);err(tc_read_transfer(stale,0).status==TC_NO_HANDLE?(tc_reply){TC_NO_HANDLE,0,0}:(tc_reply){0,0,0},TC_NO_HANDLE);
 // Construct independent MCSW image, two canonical sorted records.
 enum {N=16+14+13+4096};uint8_t input[N];memset(input,0,sizeof(input));
 memcpy(input,"MCSW\1\1\0\0",8);put32(input+8,2);
 put32(input+12,(uint32_t)-16);put32(input+16,0);put32(input+20,0);input[24]=0;input[25]=2;
 put32(input+26,0);put32(input+30,0);put32(input+34,0);input[38]=1;
 for(int i=0;i<4096;i++)input[39+i]=(uint8_t)(i%72);
 fix(input,N);
 upload(h[0],TC_UPLOAD_SNAPSHOT,input,N);ok(tc_finish_upload(h[0]));assert(ok(tc_staged_bytes(h[0]))==0);
 assert(ok(tc_revision(h[0]))==1);err(tc_get(h[1],0,0,0),TC_MISSING);
 for(int y=0;y<16;y++)for(int z=0;z<16;z++)for(int x=0;x<16;x++){
    assert(ok(tc_get(h[0],x,y,z))==(uint64_t)((x+16*z+256*y)%72));
    assert(ok(tc_get(h[0],x-16,y,z))==2);
 }
 err(tc_get(h[0],16,0,0),TC_MISSING);err(tc_get(h[0],INT32_MAX,0,0),TC_COORDINATE);
 tc_memory_reply m=tc_memory(h[0]);assert(m.status==0&&m.sections==2&&m.dense_sections==1&&m.payload_bytes==4096);
 assert(ok(tc_prepare_snapshot(h[0]))==N);uint8_t *b=download(h[0],N);assert(memcmp(b,input,N)==0);free(b);
 // All typed states storable, unsupported geometry fails closed and no old mesh.
 tc_mesh_reply mesh=tc_build_mesh(h[0],0,0,0,TC_MESH_GREEDY);assert(mesh.status==TC_UNSUPPORTED&&mesh.unsupported_state==7&&mesh.local[0]==7);
 assert(tc_mesh_info(h[0]).status==TC_NO_MESH);
 // Failed restore preserves all world bytes and old revision.
 uint64_t rev=ok(tc_revision(h[0]));
 for(int kind=0;kind<4;kind++){
   uint8_t bad[N];memcpy(bad,input,N);
   if(kind==0)bad[N-1]^=1;
   if(kind==1){bad[39]=72;fix(bad,N);}
   if(kind==2){bad[38]=2;fix(bad,N);}
   if(kind==3){memcpy(bad+26,bad+12,12);fix(bad,N);}
   upload(h[0],TC_UPLOAD_SNAPSHOT,bad,N);err(tc_finish_upload(h[0]),kind==0?TC_CHECKSUM:kind==1?TC_STATE:kind==2?TC_TAG:TC_ORDER);
   assert(ok(tc_staged_bytes(h[0]))==0);assert(ok(tc_revision(h[0]))==rev);assert(ok(tc_prepare_snapshot(h[0]))==N);
   b=download(h[0],N);assert(memcmp(b,input,N)==0);free(b);
 }
 // Separate session mesh geometry and build-Busy invalidation.
 ok(tc_insert_uniform(h[1],0,0,0,0));ok(tc_edit(h[1],1,1,1,9));
 mesh=tc_build_mesh(h[1],0,0,0,TC_MESH_GREEDY);assert(mesh.status==0&&mesh.quad_count==6&&mesh.deferred_count==0);
 tc_output_chunk q=tc_mesh_chunk(h[1],0);assert(q.status==0&&q.len==48);
 for(int i=0;i<6;i++){uint64_t v=ok(tc_mesh_quad(h[1],i));for(int j=0;j<8;j++)assert(q.data[i*8+j]==(uint8_t)(v>>(8*j)));}
 assert(tc_mesh_chunk(h[1],6).len==0&&tc_mesh_chunk(h[1],7).status==TC_RANGE);
 ok(tc_prepare_mcsr(h[1],0,0,0));assert(tc_build_mesh(h[1],0,0,0,0).status==TC_BUSY);assert(tc_mesh_info(h[1]).status==TC_NO_MESH);
 b=download(h[1],4120);assert(!memcmp(b,"MCSR",4));upload(h[2],TC_UPLOAD_MCSR,b,4120);ok(tc_finish_upload(h[2]));free(b);
 assert(ok(tc_get(h[2],1,1,1))==9);err(tc_get(h[2],-16,0,0),TC_MISSING);
 // Concurrent direct C calls serialize globally; stale IDs never alias.
 ok(tc_edit(h[1],0,0,0,1));struct task task={h[1],stale};pthread_t threads[8];
 for(int i=0;i<8;i++)assert(pthread_create(&threads[i],0,worker,&task)==0);
 for(int i=0;i<8;i++)assert(pthread_join(threads[i],0)==0);
 for(int i=0;i<4;i++){ok(tc_free(h[i]));err(tc_free(h[i]),TC_NO_HANDLE);}
 assert(ok(tc_total_staged_bytes())==0);
 printf("PASS %u independent direct C ABI assertions + 480000 multithreaded calls, handle/staging/rollback/mesh/EOF/tail checks\n",checks);
}
