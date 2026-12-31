// SPDX-License-Identifier: Apache-2.0
// Actual Rust C ABI + two host EGL contexts, no Android runtime or GPU speed claim.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>
typedef void* E;
extern E eglGetDisplay(E); extern unsigned eglInitialize(E,int*,int*);
extern unsigned eglBindAPI(unsigned); extern unsigned eglChooseConfig(E,const int*,E*,int,int*);
extern E eglCreatePbufferSurface(E,E,const int*); extern E eglCreateContext(E,E,E,const int*);
extern unsigned eglMakeCurrent(E,E,E,E); extern unsigned eglDestroyContext(E,E);
extern unsigned eglDestroySurface(E,E); extern unsigned eglTerminate(E);
extern void glReadPixels(int,int,int,int,unsigned,unsigned,void*);
extern unsigned glGetError(void);
extern int32_t voxel_surface_created(void);extern void voxel_resize(int32_t,int32_t);
extern int32_t voxel_frame(float,float,float,float,float,uint32_t);
extern int32_t voxel_stats(int64_t*,size_t);
extern int32_t voxel_set_packed(int32_t);
extern size_t voxel_save(uint8_t*,size_t);extern int32_t voxel_load(const uint8_t*,size_t);
int main(void){
 E d=eglGetDisplay(NULL);assert(d);
 int major=0,minor=0;assert(eglInitialize(d,&major,&minor));assert(eglBindAPI(0x30a0));
 int attr[]={0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038};
 E cfg=NULL;int count=0;assert(eglChooseConfig(d,attr,&cfg,1,&count)&&count==1);
 int surfattr[]={0x3057,64,0x3056,64,0x3038},ctxattr[]={0x3098,3,0x3038};
 uint8_t save[65536],copy[65536];unsigned char first[16384],before[16384],after[16384];
 size_t n=0;int64_t stats[5]={0};assert(!voxel_stats(NULL,5));assert(!voxel_stats(stats,4));
 for(int j=0;j<2;j++){
  E surf=eglCreatePbufferSurface(d,cfg,surfattr);assert(surf);
  E ctx=eglCreateContext(d,cfg,NULL,ctxattr);assert(ctx);
  assert(eglMakeCurrent(d,surf,surf,ctx));assert(voxel_surface_created());voxel_resize(64,64);
  if(j==0){assert(voxel_frame(0,0,0,0,0,0)==0);assert(!voxel_stats(stats,5));assert(voxel_set_packed(1));}
  assert(voxel_frame(0,0,0,0,0,0)==0);
  assert(voxel_stats(stats,5));assert(stats[0]>0&&stats[1]==stats[0]*4&&stats[2]>=stats[1]);
  assert(stats[3]==4);assert(stats[4]==(j==0?4:0));
  glReadPixels(0,0,64,64,0x1908,0x1401,after);assert(glGetError()==0);
  if(j==0){
   memcpy(first,after,sizeof after);int terrain=0;
   for(int i=0;i<16384;i+=4) if(after[i]!=110||after[i+1]!=171||after[i+2]!=230)terrain++;
   assert(terrain>100);printf("visible terrain pixels: %d/4096\n",terrain);
   assert(voxel_frame(0.016f,0,0,0.9f,-0.15f,0)==0);
   assert(voxel_stats(stats,5)&&stats[3]==4&&stats[4]==0);
   glReadPixels(0,0,64,64,0x1908,0x1401,before);assert(glGetError()==0);
   assert(memcmp(first,before,sizeof before)!=0);n=voxel_save(save,sizeof save);assert(n==12304);
  }else{
   // Recreated GL context must re-upload while preserving unchanged CPU world/view.
   assert(memcmp(before,after,sizeof after)==0);
   assert(voxel_save(copy,sizeof copy)==n&&!memcmp(copy,save,n));
   copy[127]^=1;assert(!voxel_load(copy,n));assert(voxel_save(copy,sizeof copy)==n&&!memcmp(copy,save,n));
   assert(voxel_load(save,n));assert(voxel_frame(0,0,0,0,0,0)==0);
   assert(voxel_stats(stats,5)&&stats[3]==8&&stats[4]==4);
   assert(voxel_set_packed(0));assert(voxel_frame(0,0,0,0,0,0)==0);assert(!voxel_stats(stats,5));
   assert(voxel_save(copy,sizeof copy)==n&&!memcmp(copy,save,n));
   assert(voxel_set_packed(1));assert(voxel_frame(0,0,0,0,0,0)==0);assert(voxel_stats(stats,5)&&stats[3]==12&&stats[4]==4);
  }
  assert(eglMakeCurrent(d,NULL,NULL,NULL));assert(eglDestroyContext(d,ctx));assert(eglDestroySurface(d,surf));
 }
 assert(eglTerminate(d));
 puts("PASS actual Rust C ABI frame, input, save, corrupt rejection GL-context recreation and explicit baseline/packed switches");
}
