// SPDX-License-Identifier: Apache-2.0
#include <jni.h>
#include <stddef.h>
#include <stdint.h>
#define J(n) Java_io_opencore_voxelpreview_OriginalScene3DPreview_##n
#define INFO 112
#define UNUSED (void)e;(void)c
extern int64_t scene3_open(int32_t,int32_t,int32_t,int32_t,float,float,float,int32_t);
extern int32_t scene3_create(int64_t,int64_t,int32_t,int32_t);
extern int32_t scene3_control(int64_t,int64_t,int64_t,int32_t,float,float,float,float,float);
extern int64_t scene3_begin_shift(int64_t,int64_t,int64_t,int32_t,int32_t,int32_t);
extern int64_t scene3_begin_teleport(int64_t,int64_t,int64_t,int32_t,int32_t,int32_t,float,float,float);
extern int32_t scene3_stage(int64_t,int64_t,int64_t);
extern int32_t scene3_commit(int64_t,int64_t,int64_t);
extern int32_t scene3_cancel(int64_t,int64_t,int64_t);
extern int32_t scene3_teleport_current(int64_t,int64_t,int64_t,float,float,float);
extern int32_t scene3_draw(int64_t,int64_t,int64_t);
extern int32_t scene3_reset(int64_t,int64_t);
extern int32_t scene3_release(int64_t,int64_t);
extern int32_t scene3_context_lost(int64_t,int64_t);
extern int32_t scene3_close(int64_t,int64_t);
extern int32_t scene3_info(int64_t,int64_t*,size_t);
extern int64_t scene3_copy_target_create(int64_t,int64_t,int32_t,int32_t,int64_t);
extern int32_t scene3_copy_current(int64_t,int64_t,int64_t,int64_t,int64_t);
extern int32_t scene3_copy_target_close(int64_t,int64_t,int64_t);
JNIEXPORT jlong JNICALL J(nativeSceneOpen)(JNIEnv*e,jclass c,jint seed,jint x,jint y,jint z,jfloat fx,jfloat fy,jfloat fz,jint profile){UNUSED;return (jlong)scene3_open(seed,x,y,z,fx,fy,fz,profile);}
JNIEXPORT jint JNICALL J(nativeSceneRendererCreate)(JNIEnv*e,jclass c,jlong s,jlong g,jint w,jint h){UNUSED;return scene3_create(s,g,w,h);}
JNIEXPORT jint JNICALL J(nativeSceneControl)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jint k,jfloat dt,jfloat x,jfloat z,jfloat y,jfloat p){UNUSED;return scene3_control(s,g,r,k,dt,x,z,y,p);}
JNIEXPORT jlong JNICALL J(nativeSceneBeginShift)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jint x,jint y,jint z){UNUSED;return (jlong)scene3_begin_shift(s,g,r,x,y,z);}
JNIEXPORT jlong JNICALL J(nativeSceneBeginTeleport)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jint x,jint y,jint z,jfloat fx,jfloat fy,jfloat fz){UNUSED;return (jlong)scene3_begin_teleport(s,g,r,x,y,z,fx,fy,fz);}
JNIEXPORT jint JNICALL J(nativeSceneStage)(JNIEnv*e,jclass c,jlong s,jlong g,jlong t){UNUSED;return scene3_stage(s,g,t);}
JNIEXPORT jint JNICALL J(nativeSceneCommit)(JNIEnv*e,jclass c,jlong s,jlong g,jlong t){UNUSED;return scene3_commit(s,g,t);}
JNIEXPORT jint JNICALL J(nativeSceneCancel)(JNIEnv*e,jclass c,jlong s,jlong g,jlong t){UNUSED;return scene3_cancel(s,g,t);}
JNIEXPORT jint JNICALL J(nativeSceneTeleportCurrent)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jfloat x,jfloat y,jfloat z){UNUSED;return scene3_teleport_current(s,g,r,x,y,z);}
JNIEXPORT jint JNICALL J(nativeSceneDraw)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r){UNUSED;return scene3_draw(s,g,r);}
JNIEXPORT jint JNICALL J(nativeSceneReset)(JNIEnv*e,jclass c,jlong s,jlong g){UNUSED;return scene3_reset(s,g);}
JNIEXPORT jint JNICALL J(nativeSceneRelease)(JNIEnv*e,jclass c,jlong s,jlong g){UNUSED;return scene3_release(s,g);}
JNIEXPORT jint JNICALL J(nativeSceneContextLost)(JNIEnv*e,jclass c,jlong s,jlong g){UNUSED;return scene3_context_lost(s,g);}
JNIEXPORT jint JNICALL J(nativeSceneClose)(JNIEnv*e,jclass c,jlong s,jlong r){UNUSED;return scene3_close(s,r);}
JNIEXPORT jlongArray JNICALL J(nativeSceneInfo)(JNIEnv*e,jclass c,jlong s){
 (void)c;int64_t v[INFO];if(scene3_info(s,v,INFO)!=0)return NULL;
 jlong out[INFO];for(size_t i=0;i<INFO;i++)out[i]=(jlong)v[i];
 jlongArray a=(*e)->NewLongArray(e,INFO);if(a)(*e)->SetLongArrayRegion(e,a,0,INFO,out);return (*e)->ExceptionCheck(e)?NULL:a;
}
JNIEXPORT jlong JNICALL J(nativeSceneCopyTargetCreate)(JNIEnv*e,jclass c,jlong s,jlong g,jint w,jint h,jlong budget){UNUSED;return (jlong)scene3_copy_target_create(s,g,w,h,budget);}
JNIEXPORT jint JNICALL J(nativeSceneCopyCurrent)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong seq,jlong target){UNUSED;return scene3_copy_current(s,g,r,seq,target);}
JNIEXPORT jint JNICALL J(nativeSceneCopyTargetClose)(JNIEnv*e,jclass c,jlong s,jlong g,jlong target){UNUSED;return scene3_copy_target_close(s,g,target);}
#if defined(SCENE_HOST_TEST)
#include <stdlib.h>
#define TEST(n) Java_io_opencore_voxelpreview_Scene3DHostEgl_##n
extern int32_t scene3_test_inject(int64_t,int64_t,int32_t);
extern int32_t scene3_test_snapshot(int64_t,int64_t,int32_t,uint8_t*,size_t);
extern int32_t scene3_test_corrupt(int64_t,int64_t,int64_t);
JNIEXPORT jint JNICALL TEST(inject)(JNIEnv*e,jclass c,jlong s,jlong g,jint k){UNUSED;return scene3_test_inject(s,g,k);}
JNIEXPORT jint JNICALL TEST(corruptStage)(JNIEnv*e,jclass c,jlong s,jlong g,jlong t){UNUSED;return scene3_test_corrupt(s,g,t);}
static jbyteArray test_snapshot(JNIEnv*e,jlong s,jlong g,int32_t kind){
 const size_t n=160u*120u*8u;uint8_t *p=malloc(n);if(!p)return NULL;
 if(scene3_test_snapshot(s,g,kind,p,n)!=0){free(p);return NULL;}
 jbyteArray b=(*e)->NewByteArray(e,(jsize)n);if(b)(*e)->SetByteArrayRegion(e,b,0,(jsize)n,(const jbyte*)p);free(p);return (*e)->ExceptionCheck(e)?NULL:b;
}
JNIEXPORT jbyteArray JNICALL TEST(snapshot)(JNIEnv*e,jclass c,jlong s,jlong g,jboolean reference){(void)c;return test_snapshot(e,s,g,reference==JNI_TRUE);}
JNIEXPORT jbyteArray JNICALL TEST(snapshotCopy)(JNIEnv*e,jclass c,jlong s,jlong g){(void)c;return test_snapshot(e,s,g,2);}
#endif
