// SPDX-License-Identifier: Apache-2.0
// Host-only explicit EGL pbuffer lifetime, no implicit GLSurfaceView swap.
// Deliberately create a second same-config surface under the SAME context.
#include <jni.h>
#include <stddef.h>
typedef void *E;
extern E eglGetDisplay(E);extern unsigned eglInitialize(E,int*,int*);extern unsigned eglBindAPI(unsigned);
extern unsigned eglChooseConfig(E,const int*,E*,int,int*);extern unsigned eglGetConfigAttrib(E,E,int,int*);
extern E eglCreatePbufferSurface(E,E,const int*);extern E eglCreateContext(E,E,E,const int*);
extern unsigned eglMakeCurrent(E,E,E,E);extern unsigned eglDestroyContext(E,E);extern unsigned eglDestroySurface(E,E);
extern int eglGetError(void);
#define J(n) Java_io_opencore_voxelpreview_EditableScene3DHostEgl_##n
static _Thread_local E d,c,s[2];
JNIEXPORT jboolean JNICALL J(create)(JNIEnv*e,jclass k,jboolean depth,jint w,jint h){
 (void)e;(void)k;if(c||w<1||h<1||w>512||h>512)return JNI_FALSE;
 d=eglGetDisplay(NULL);int x=0,y=0,n=0;E cs[256],cfg=NULL;
 const int attr[]={0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,depth?24:0,0x3038};
 if(!d||!eglInitialize(d,&x,&y)||!eglBindAPI(0x30a0)||!eglChooseConfig(d,attr,cs,256,&n))return JNI_FALSE;
 for(int i=0;i<n&&i<256&&!cfg;i++){
  const int a[]={0x3024,0x3023,0x3022,0x3021,0x3025,0x3026,0x3032,0x3031};const int want[]={8,8,8,8,depth?24:0,0,0,0};int yes=1;
  for(int j=0;j<8;j++){int v=-1;yes&=eglGetConfigAttrib(d,cs[i],a[j],&v)&&v==want[j];}if(yes)cfg=cs[i];
 }
 if(!cfg)return JNI_FALSE;
 const int pbuf[]={0x3057,w,0x3056,h,0x3038},ctx[]={0x3098,3,0x3038};
 s[0]=eglCreatePbufferSurface(d,cfg,pbuf);s[1]=eglCreatePbufferSurface(d,cfg,pbuf);c=eglCreateContext(d,cfg,NULL,ctx);
 if(s[0]&&s[1]&&c&&eglMakeCurrent(d,s[0],s[0],c)&&eglGetError()==0x3000)return JNI_TRUE;
 if(c){eglDestroyContext(d,c);c=NULL;}for(int i=0;i<2;i++)if(s[i]){eglDestroySurface(d,s[i]);s[i]=NULL;}return JNI_FALSE;
}
JNIEXPORT jboolean JNICALL J(bind)(JNIEnv*e,jclass k,jint draw,jint read){
 (void)e;(void)k;if(!d||!c||draw<0||draw>1||read<0||read>1)return JNI_FALSE;
 return eglMakeCurrent(d,s[draw],s[read],c)&&eglGetError()==0x3000?JNI_TRUE:JNI_FALSE;
}
JNIEXPORT jboolean JNICALL J(destroy)(JNIEnv*e,jclass k){
 (void)e;(void)k;if(!d||!c)return JNI_FALSE;
 if(!eglMakeCurrent(d,NULL,NULL,NULL))return JNI_FALSE;
 unsigned ok=eglDestroyContext(d,c);ok&=eglDestroySurface(d,s[0]);ok&=eglDestroySurface(d,s[1]);c=s[0]=s[1]=NULL;
 return ok&&eglGetError()==0x3000?JNI_TRUE:JNI_FALSE;
}
extern unsigned eglQuerySurface(E,E,int,int*);
JNIEXPORT jboolean JNICALL J(rawEglError)(JNIEnv*e,jclass k){
 (void)e;(void)k;if(!d||!c)return JNI_FALSE;int n=0;
 return eglQuerySurface(d,NULL,0x3057,&n)==0?JNI_TRUE:JNI_FALSE;
}
