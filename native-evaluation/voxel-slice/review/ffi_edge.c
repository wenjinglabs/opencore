#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <assert.h>
#include <string.h>
#include <stdio.h>
#include <math.h>
extern int32_t voxel_surface_created(void);
extern void voxel_resize(int32_t,int32_t);
extern int32_t voxel_frame(float,float,float,float,float,uint32_t);
extern size_t voxel_save(uint8_t*,size_t);
extern int32_t voxel_load(const uint8_t*,size_t);
int main(){
 uint8_t x[65536], y[65536];size_t n=voxel_save(x,sizeof x);
 assert(n==12304);
 assert(voxel_save(NULL,12304)==0);
 assert(voxel_save(y,0)==0);
 assert(voxel_save(y,12303)==0);
 assert(voxel_save(y,65537)==0);
 assert(!voxel_load(NULL,n)&&!voxel_load(x,0)&&!voxel_load(x,n-1)&&!voxel_load(x,65537));
 memcpy(y,x,n);y[127]^=1;assert(!voxel_load(y,n));
 assert(voxel_save(y,sizeof y)==n && !memcmp(y,x,n));
 assert(voxel_load(x,n));
 assert(voxel_save(y,sizeof y)==n && !memcmp(y,x,n));
 // No real GLES context: caller must not report a frame/surface as successful.
 assert(voxel_surface_created()==0);
 assert(voxel_frame(NAN,INFINITY,-INFINITY,NAN,INFINITY,UINT32_MAX)!=0);
 voxel_resize(INT32_MAX,1);
 assert(voxel_save(y,sizeof y)==n && !memcmp(y,x,n));
 puts("FFI edge checks passed; no context means no successful frame, invalid save/load preserves bytes");
}
