// SPDX-License-Identifier: Apache-2.0
// Test-only surfaceless EGL pbuffer helper, not packaged on Android.
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
typedef void *E;
extern E eglGetDisplay(E);extern unsigned eglInitialize(E,int*,int*);extern unsigned eglBindAPI(unsigned);
extern unsigned eglChooseConfig(E,const int*,E*,int,int*);extern E eglCreatePbufferSurface(E,E,const int*);
extern E eglCreateContext(E,E,E,const int*);extern unsigned eglMakeCurrent(E,E,E,E);
extern unsigned eglDestroyContext(E,E);extern unsigned eglDestroySurface(E,E);extern unsigned eglTerminate(E);
extern E eglGetCurrentContext(void);extern void glReadPixels(int,int,int,int,unsigned,unsigned,void*);extern unsigned glGetError(void);
#define W 160
#define H 120
#define J(name) Java_io_opencore_voxelpreview_EditableHostEgl_##name
static _Thread_local E display,config,contexts[2],surfaces[2];
static unsigned bind(int slot){
    if(!display)return 0;
    if(slot==-1)return eglMakeCurrent(display,NULL,NULL,NULL);
    if(slot<0||slot>1||!contexts[slot]||!surfaces[slot])return 0;
    return eglMakeCurrent(display,surfaces[slot],surfaces[slot],contexts[slot]);
}
JNIEXPORT jboolean JNICALL J(create)(JNIEnv*e,jclass c,jint slot){
    (void)e;(void)c;if(slot<0||slot>1||contexts[slot])return JNI_FALSE;
    if(!display){
        display=eglGetDisplay(NULL);int x=0,y=0,n=0;
        const int attr[]={0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,24,0x3038};
        if(!display||!eglInitialize(display,&x,&y)||!eglBindAPI(0x30a0)||!eglChooseConfig(display,attr,&config,1,&n)||n!=1){display=config=NULL;return JNI_FALSE;}
    }
    const int pbuf[]={0x3057,W,0x3056,H,0x3038},ctx[]={0x3098,3,0x3038};
    surfaces[slot]=eglCreatePbufferSurface(display,config,pbuf);
    contexts[slot]=eglCreateContext(display,config,NULL,ctx);
    if(!surfaces[slot]||!contexts[slot]){
        if(surfaces[slot])eglDestroySurface(display,surfaces[slot]);
        if(contexts[slot])eglDestroyContext(display,contexts[slot]);
        contexts[slot]=surfaces[slot]=NULL;return JNI_FALSE;
    }
    return bind(slot)?JNI_TRUE:JNI_FALSE;
}
JNIEXPORT jboolean JNICALL J(makeCurrent)(JNIEnv*e,jclass c,jint slot){(void)e;(void)c;return bind(slot)?JNI_TRUE:JNI_FALSE;}
JNIEXPORT jboolean JNICALL J(destroy)(JNIEnv*e,jclass c,jint slot){
    (void)e;(void)c;if(slot<0||slot>1||!display||!contexts[slot]||!surfaces[slot])return JNI_FALSE;
    if(eglGetCurrentContext()==contexts[slot]&&!bind(-1))return JNI_FALSE;
    unsigned ok=eglDestroyContext(display,contexts[slot]);ok&=eglDestroySurface(display,surfaces[slot]);contexts[slot]=surfaces[slot]=NULL;
    // Keep process display initialized for other test threads; EGL context
    // and surfaces are destroyed. No production lifecycle implication.
    return ok?JNI_TRUE:JNI_FALSE;
}
static int pixels(uint8_t *rgba){if(!eglGetCurrentContext())return 0;glReadPixels(0,0,W,H,0x1908,0x1401,rgba);return glGetError()==0;}
JNIEXPORT jlong JNICALL J(pixelDigest)(JNIEnv*e,jclass c){
    (void)e;(void)c;uint8_t a[W*H*4];if(!pixels(a))return -1;
    uint64_t h=UINT64_C(14695981039346656037);for(size_t i=0;i<sizeof(a);i++){h^=a[i];h*=UINT64_C(1099511628211);}
    return (jlong)(h&UINT64_C(0x7fffffffffffffff));
}
JNIEXPORT jint JNICALL J(nonSky)(JNIEnv*e,jclass c){
    (void)e;(void)c;uint8_t a[W*H*4];if(!pixels(a))return -1;int n=0;
    for(size_t i=0;i<sizeof(a);i+=4){if(a[i]<109||a[i]>111||a[i+1]<170||a[i+1]>172||a[i+2]<229||a[i+2]>231||a[i+3]!=255)n++;}
    return n;
}
extern void glEnable(unsigned);
JNIEXPORT void JNICALL J(injectError)(JNIEnv*e,jclass c){(void)e;(void)c;glEnable(0xffffffffu);}
