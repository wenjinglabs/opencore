// SPDX-License-Identifier: Apache-2.0
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
#define INFO_LEN 35
#define JNI(name) Java_io_opencore_voxelpreview_StreamingPreviewActivity_##name
extern int64_t streaming_open(int32_t,int32_t,int32_t);
extern int32_t streaming_create(int64_t,int64_t);
extern int32_t streaming_frame(int64_t,int64_t,float,float,float,float,float,int32_t,int32_t);
extern int32_t streaming_move(int64_t,int64_t,int32_t,int32_t,int32_t);
extern int32_t streaming_release(int64_t,int64_t);
extern int32_t streaming_abandon(int64_t,int64_t);
extern int32_t streaming_close(int64_t);
extern int32_t streaming_info(int64_t,int64_t*,size_t);
JNIEXPORT jlong JNICALL JNI(nativeStreamingOpen)(JNIEnv *e,jclass c,jint seed,jint x,jint z){(void)e;(void)c;return (jlong)streaming_open(seed,x,z);}
JNIEXPORT jint JNICALL JNI(nativeStreamingRendererCreate)(JNIEnv *e,jclass c,jlong s,jlong g){(void)e;(void)c;return streaming_create(s,g);}
JNIEXPORT jint JNICALL JNI(nativeStreamingFrame)(JNIEnv *e,jclass c,jlong s,jlong g,jfloat dt,jfloat x,jfloat z,jfloat yaw,jfloat pitch,jint w,jint h){(void)e;(void)c;return streaming_frame(s,g,dt,x,z,yaw,pitch,w,h);}
JNIEXPORT jint JNICALL JNI(nativeStreamingMove)(JNIEnv *e,jclass c,jlong s,jlong g,jint x,jint z,jint mode){(void)e;(void)c;return streaming_move(s,g,x,z,mode);}
JNIEXPORT jint JNICALL JNI(nativeStreamingRelease)(JNIEnv *e,jclass c,jlong s,jlong g){(void)e;(void)c;return streaming_release(s,g);}
JNIEXPORT jint JNICALL JNI(nativeStreamingAbandon)(JNIEnv *e,jclass c,jlong s,jlong g){(void)e;(void)c;return streaming_abandon(s,g);}
JNIEXPORT jint JNICALL JNI(nativeStreamingClose)(JNIEnv *e,jclass c,jlong s){(void)e;(void)c;return streaming_close(s);}
JNIEXPORT jlongArray JNICALL JNI(nativeStreamingInfo)(JNIEnv *e,jclass c,jlong s){
    (void)c;int64_t values[INFO_LEN];if(streaming_info(s,values,INFO_LEN)!=0)return NULL;
    jlong out[INFO_LEN];for(size_t i=0;i<INFO_LEN;i++)out[i]=(jlong)values[i];
    jlongArray a=(*e)->NewLongArray(e,INFO_LEN);if(a)(*e)->SetLongArrayRegion(e,a,0,INFO_LEN,out);
    return (*e)->ExceptionCheck(e)?NULL:a;
}
