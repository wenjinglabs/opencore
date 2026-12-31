// SPDX-License-Identifier: Apache-2.0
// Host-only readback, no renderer mutation/default-state assumption beyond
// actual checked live pbuffer dimensions, read framebuffer 0 and no GL error.
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
extern void *eglGetCurrentDisplay(void);
extern void *eglGetCurrentContext(void);
extern void *eglGetCurrentSurface(int);
extern unsigned eglQuerySurface(void*,void*,int,int*);
extern void glGetIntegerv(unsigned,int*);
extern unsigned glGetError(void);
extern void glReadPixels(int,int,int,int,unsigned,unsigned,void*);
JNIEXPORT jbyteArray JNICALL Java_io_opencore_voxelpreview_PgoHeldout_legacyPixels(JNIEnv *e,jclass c){
 (void)c;void*d=eglGetCurrentDisplay(),*ctx=eglGetCurrentContext(),*draw=eglGetCurrentSurface(0x3059),*read=eglGetCurrentSurface(0x305A);int w=0,h=0,fb=-1,pack=0,pack_buffer=-1,row=-1,skip_rows=-1,skip_pixels=-1;
 if(!d||!ctx||!draw||draw!=read||!eglQuerySurface(d,read,0x3057,&w)||!eglQuerySurface(d,read,0x3056,&h)||w!=160||h!=120)return NULL;
 if(glGetError()!=0)return NULL;
 glGetIntegerv(0x8CAA,&fb);glGetIntegerv(0x0D05,&pack);glGetIntegerv(0x88ED,&pack_buffer);glGetIntegerv(0x0D02,&row);glGetIntegerv(0x0D03,&skip_rows);glGetIntegerv(0x0D04,&skip_pixels);
 if(glGetError()!=0||fb!=0||pack_buffer!=0||row!=0||skip_rows!=0||skip_pixels!=0||(pack!=1&&pack!=2&&pack!=4&&pack!=8))return NULL;
 uint8_t pixels[160*120*4];glReadPixels(0,0,160,120,0x1908,0x1401,pixels);if(glGetError()!=0)return NULL;
 jbyteArray a=(*e)->NewByteArray(e,sizeof(pixels));if(a)(*e)->SetByteArrayRegion(e,a,0,sizeof(pixels),(const jbyte*)pixels);return (*e)->ExceptionCheck(e)?NULL:a;
}
