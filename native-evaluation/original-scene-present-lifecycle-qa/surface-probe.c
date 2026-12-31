// SPDX-License-Identifier: Apache-2.0
// Independent host EGL queries: no rendering, no ownership mutation,
// no native address export and no claim of device display.
#include <jni.h>
#include <stddef.h>
typedef void *E;
extern E eglGetCurrentDisplay(void);extern E eglGetCurrentContext(void);extern E eglGetCurrentSurface(int);
extern unsigned eglQuerySurface(E,E,int,int*);extern unsigned eglQueryContext(E,E,int,int*);
extern unsigned eglChooseConfig(E,const int*,E*,int,int*);extern unsigned eglGetConfigAttrib(E,E,int,int*);
extern int eglGetError(void);
JNIEXPORT jintArray JNICALL Java_io_opencore_voxelpreview_SurfaceProbe_query(JNIEnv*e,jclass k){
 (void)k;E d=eglGetCurrentDisplay(),ctx=eglGetCurrentContext(),draw=eglGetCurrentSurface(0x3059),read=eglGetCurrentSurface(0x305a);
 if(!d||!ctx||!draw||!read)return NULL;
 jint v[19]={draw==read,0};int val=0,cid=0,n=0;E cfg=NULL;
 const int field[]={0x3057,0x3056,0x3028,0x3086};for(int i=0;i<4;i++){if(!eglQuerySurface(d,draw,field[i],&val))return NULL;v[1+i]=val;}
 for(int i=0;i<4;i++){if(!eglQuerySurface(d,read,field[i],&val))return NULL;v[5+i]=val;}
 if(!eglQueryContext(d,ctx,0x3028,&cid))return NULL;
 v[9]=cid;
 const int attrs[]={0x3028,cid,0x3038};if(!eglChooseConfig(d,attrs,&cfg,1,&n)||!cfg||n!=1)return NULL;
 const int config[]={0x3024,0x3023,0x3022,0x3021,0x3025,0x3026,0x3032,0x3031,0x303f};
 for(int i=0;i<9;i++){if(!eglGetConfigAttrib(d,cfg,config[i],&val))return NULL;v[10+i]=val;}
 if(eglGetError()!=0x3000)return NULL;
 jintArray arr=(*e)->NewIntArray(e,19);if(arr)(*e)->SetIntArrayRegion(e,arr,0,19,v);
 return (*e)->ExceptionCheck(e)?NULL:arr;
}
