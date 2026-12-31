// SPDX-License-Identifier: Apache-2.0
// Test-only EGL pbuffer/JNI helper; no Android build dependency or export.
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
typedef void* E;
extern E eglGetDisplay(E);
extern unsigned eglInitialize(E,int*,int*);
extern unsigned eglBindAPI(unsigned);
extern unsigned eglChooseConfig(E,const int*,E*,int,int*);
extern E eglCreatePbufferSurface(E,E,const int*);
extern E eglCreateContext(E,E,E,const int*);
extern unsigned eglMakeCurrent(E,E,E,E);
extern unsigned eglDestroyContext(E,E);
extern unsigned eglDestroySurface(E,E);
extern unsigned eglTerminate(E);
extern void glReadPixels(int,int,int,int,unsigned,unsigned,void*);
extern unsigned glGetError(void);
#define W 160
#define H 120
static _Thread_local E display,context,surface,config,foreign_context;
static void stop(void){
    if(display){
        eglMakeCurrent(display,NULL,NULL,NULL);
        if(foreign_context)eglDestroyContext(display,foreign_context);
        if(context)eglDestroyContext(display,context);
        if(surface)eglDestroySurface(display,surface);
        eglTerminate(display);
    }
    display=context=surface=config=foreign_context=NULL;
}
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeHostStart(JNIEnv*env,jclass c){
    (void)env;(void)c;stop();display=eglGetDisplay(NULL);
    int x=0,y=0,n=0;config=NULL;
    const int attr[]={0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3021,8,0x3025,16,0x3038};
    const int pbuf[]={0x3057,W,0x3056,H,0x3038},ctx[]={0x3098,3,0x3038};
    if(!display||!eglInitialize(display,&x,&y)||!eglBindAPI(0x30a0)||
       !eglChooseConfig(display,attr,&config,1,&n)||n!=1||
       !(surface=eglCreatePbufferSurface(display,config,pbuf))||
       !(context=eglCreateContext(display,config,NULL,ctx))||
       !eglMakeCurrent(display,surface,surface,context)){
        stop();return JNI_FALSE;
    }
    return JNI_TRUE;
}
// Keep original game context alive while an unshared foreign context is
// current on this same test thread. Both EGL handles must be distinct.
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeHostForeignContext(JNIEnv*env,jclass c,jboolean enabled){
    (void)env;(void)c;
    if(!display||!context||!surface||!config)return JNI_FALSE;
    if(enabled){
        if(foreign_context)return JNI_FALSE;
        const int attr[]={0x3098,3,0x3038};
        foreign_context=eglCreateContext(display,config,NULL,attr);
        if(!foreign_context||foreign_context==context)return JNI_FALSE;
        if(!eglMakeCurrent(display,surface,surface,foreign_context)){
            eglDestroyContext(display,foreign_context);foreign_context=NULL;return JNI_FALSE;
        }
        return JNI_TRUE;
    }
    if(!foreign_context||!eglMakeCurrent(display,surface,surface,context))return JNI_FALSE;
    unsigned ok=eglDestroyContext(display,foreign_context);foreign_context=NULL;
    return ok?JNI_TRUE:JNI_FALSE;
}
JNIEXPORT void JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeHostStop(JNIEnv*env,jclass c){(void)env;(void)c;stop();}
JNIEXPORT jlongArray JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeHostPixels(JNIEnv*env,jclass c){
    (void)c;uint8_t pixels[W*H*4];glReadPixels(0,0,W,H,0x1908,0x1401,pixels);
    if(glGetError()!=0)return NULL;
    uint64_t hash=UINT64_C(14695981039346656037);jlong non_sky=0;
    for(size_t i=0;i<sizeof(pixels);i+=4){
        uint8_t r=pixels[i],g=pixels[i+1],b=pixels[i+2];
        if(r<109||r>111||g<170||g>172||b<229||b>231||pixels[i+3]!=255)non_sky++;
        for(size_t k=0;k<4;k++){hash^=pixels[i+k];hash*=UINT64_C(1099511628211);}
    }
    jlong values[2]={non_sky,(jlong)(hash&UINT64_C(0x7fffffffffffffff))};
    jlongArray out=(*env)->NewLongArray(env,2);if(out)(*env)->SetLongArrayRegion(env,out,0,2,values);
    return (*env)->ExceptionCheck(env)?NULL:out;
}

// Test-only actual center-pixel check for an approved creative material.
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeHostCenterColor(JNIEnv*env,jclass c){
    (void)env;(void)c;uint8_t rgba[4];glReadPixels(W/2,H/2,1,1,0x1908,0x1401,rgba);
    if(glGetError()!=0)return -1;
    return (jint)(((uint32_t)rgba[0]<<16)|((uint32_t)rgba[1]<<8)|rgba[2]);
}
