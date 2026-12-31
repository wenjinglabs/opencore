// SPDX-License-Identifier: Apache-2.0
#include <jni.h>
#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>
#define J(n) Java_io_opencore_voxelpreview_EditableScene3DPreview_##n
#define INFO 224
#define BAD -1
#define UNUSED (void)e;(void)c
extern int64_t es3_open(const uint8_t*,size_t,bool,int32_t,int32_t,int32_t,int32_t,float,float,float,int32_t);
extern int32_t es3_create(int64_t,int64_t,int32_t,int32_t);
extern int64_t es3_acquire(int64_t,int64_t,int32_t,int32_t);
extern int32_t es3_control(int64_t,int64_t,int64_t,int64_t,int64_t,int32_t,float,float,float,float,float);
extern int32_t es3_select(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int32_t);
extern int64_t es3_begin_shift(int64_t,int64_t,int64_t,int64_t,int64_t,int32_t,int32_t,int32_t);
extern int64_t es3_begin_teleport(int64_t,int64_t,int64_t,int64_t,int64_t,int32_t,int32_t,int32_t,float,float,float);
extern int32_t es3_stage(int64_t,int64_t,int64_t,int32_t);
extern int32_t es3_commit(int64_t,int64_t,int64_t,int32_t);
extern int32_t es3_cancel(int64_t,int64_t,int64_t);
extern int32_t es3_teleport(int64_t,int64_t,int64_t,int64_t,int64_t,float,float,float);
extern int32_t es3_draw(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t);
extern int32_t es3_present(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int64_t);
extern int32_t es3_edit(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int32_t,int64_t,int64_t,int64_t,int64_t,int32_t);
extern int32_t es3_save(int64_t,int64_t,int64_t,int64_t,int64_t,const uint8_t*,size_t);
extern int32_t es3_reconcile(int64_t,int64_t,int64_t,int64_t,int64_t);
extern int32_t es3_reset(int64_t,int64_t);
extern int32_t es3_retire(int64_t,int64_t,int64_t);
extern int32_t es3_release(int64_t,int64_t);
extern int32_t es3_context_lost(int64_t,int64_t);
extern int32_t es3_close(int64_t,int64_t,int64_t,int64_t);
extern int64_t es3_prepare_discard(int64_t,int64_t,int64_t,int64_t);
extern int32_t es3_discard(int64_t,int64_t,bool);
extern int64_t es3_prepare_close_recovery(int64_t,int64_t,int64_t,int64_t,int64_t);
extern int32_t es3_confirm_close_recovery(int64_t,int64_t,bool);
extern int32_t es3_info(int64_t,int64_t*,size_t);
// Internal trusted app Context only, no Java user path/URI/FD.
// Same framework-derived filesDir flow as prior guarded SWD1 JNI.
JNIEXPORT jlong JNICALL J(nativeEditable3DOpen)(JNIEnv*e,jclass c,jobject ctx,jboolean create,jint seed,jint x,jint y,jint z,jfloat fx,jfloat fy,jfloat fz,jint profile){
 (void)c;if(!ctx)return BAD;
 jclass cc=(*e)->FindClass(e,"android/content/Context");if(!cc||!(*e)->IsInstanceOf(e,ctx,cc))return BAD;
 jmethodID getapp=(*e)->GetMethodID(e,cc,"getApplicationContext","()Landroid/content/Context;");if(!getapp)return BAD;
 jobject app=(*e)->CallObjectMethod(e,ctx,getapp);if((*e)->ExceptionCheck(e)||!app)return BAD;
 jmethodID getfiles=(*e)->GetMethodID(e,cc,"getFilesDir","()Ljava/io/File;");if(!getfiles)return BAD;
 jobject file=(*e)->CallObjectMethod(e,app,getfiles);if((*e)->ExceptionCheck(e)||!file)return BAD;
 jclass fc=(*e)->FindClass(e,"java/io/File");if(!fc)return BAD;
 jmethodID absolute=(*e)->GetMethodID(e,fc,"getAbsolutePath","()Ljava/lang/String;");if(!absolute)return BAD;
 jstring path=(jstring)(*e)->CallObjectMethod(e,file,absolute);if((*e)->ExceptionCheck(e)||!path)return BAD;
 jsize n=(*e)->GetStringUTFLength(e,path);if((*e)->ExceptionCheck(e)||n<=0||n>4096)return BAD;
 const char *p=(*e)->GetStringUTFChars(e,path,NULL);if(!p)return BAD;
 jlong result=(jlong)es3_open((const uint8_t*)p,(size_t)n,create==JNI_TRUE,seed,x,y,z,fx,fy,fz,profile);
 (*e)->ReleaseStringUTFChars(e,path,p);return result;
}
JNIEXPORT jint JNICALL J(nativeEditable3DRendererCreate)(JNIEnv*e,jclass c,jlong s,jlong g,jint w,jint h){UNUSED;return es3_create(s,g,w,h);}
JNIEXPORT jlong JNICALL J(nativeEditable3DDefaultAcquire)(JNIEnv*e,jclass c,jlong s,jlong g,jint w,jint h){UNUSED;return es3_acquire(s,g,w,h);}
JNIEXPORT jint JNICALL J(nativeEditable3DControl)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jint k,jfloat dt,jfloat x,jfloat z,jfloat y,jfloat p){UNUSED;return es3_control(s,g,r,d,o,k,dt,x,z,y,p);}
JNIEXPORT jint JNICALL J(nativeEditable3DSelect)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jlong sel,jint mat){UNUSED;return es3_select(s,g,r,d,o,sel,mat);}
JNIEXPORT jlong JNICALL J(nativeEditable3DBeginShift)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jint x,jint y,jint z){UNUSED;return es3_begin_shift(s,g,r,d,o,x,y,z);}
JNIEXPORT jlong JNICALL J(nativeEditable3DBeginTeleport)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jint x,jint y,jint z,jfloat fx,jfloat fy,jfloat fz){UNUSED;return es3_begin_teleport(s,g,r,d,o,x,y,z,fx,fy,fz);}
JNIEXPORT jint JNICALL J(nativeEditable3DStage)(JNIEnv*e,jclass c,jlong s,jlong g,jlong token,jint expected){UNUSED;return es3_stage(s,g,token,expected);}
JNIEXPORT jint JNICALL J(nativeEditable3DCommit)(JNIEnv*e,jclass c,jlong s,jlong g,jlong token,jint expected){UNUSED;return es3_commit(s,g,token,expected);}
JNIEXPORT jint JNICALL J(nativeEditable3DCancel)(JNIEnv*e,jclass c,jlong s,jlong g,jlong token){UNUSED;return es3_cancel(s,g,token);}
JNIEXPORT jint JNICALL J(nativeEditable3DTeleportCurrent)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jfloat x,jfloat y,jfloat z){UNUSED;return es3_teleport(s,g,r,d,o,x,y,z);}
JNIEXPORT jint JNICALL J(nativeEditable3DDraw)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jlong sel){UNUSED;return es3_draw(s,g,r,d,o,sel);}
JNIEXPORT jint JNICALL J(nativeEditable3DPresentDefault)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jlong sel,jlong front,jlong route,jlong done){UNUSED;return es3_present(s,g,r,d,o,sel,front,route,done);}
JNIEXPORT jint JNICALL J(nativeEditable3DEdit)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jlong sel,jint mat,jlong front,jlong route,jlong swap,jlong attempt,jint action){UNUSED;return es3_edit(s,g,r,d,o,sel,mat,front,route,swap,attempt,action);}
JNIEXPORT jint JNICALL J(nativeEditable3DSave)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jbyteArray digest){
 (void)c;if(!digest||(*e)->GetArrayLength(e,digest)!=32)return BAD;
 jbyte b[32];(*e)->GetByteArrayRegion(e,digest,0,32,b);if((*e)->ExceptionCheck(e))return BAD;
 return es3_save(s,g,r,d,o,(const uint8_t*)b,32);
}
JNIEXPORT jint JNICALL J(nativeEditable3DReconcile)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o){UNUSED;return es3_reconcile(s,g,r,d,o);}
JNIEXPORT jint JNICALL J(nativeEditable3DReset)(JNIEnv*e,jclass c,jlong s,jlong g){UNUSED;return es3_reset(s,g);}
JNIEXPORT jint JNICALL J(nativeEditable3DDefaultRetire)(JNIEnv*e,jclass c,jlong s,jlong g,jlong route){UNUSED;return es3_retire(s,g,route);}
JNIEXPORT jint JNICALL J(nativeEditable3DRelease)(JNIEnv*e,jclass c,jlong s,jlong g){UNUSED;return es3_release(s,g);}
JNIEXPORT jint JNICALL J(nativeEditable3DContextLost)(JNIEnv*e,jclass c,jlong s,jlong g){UNUSED;return es3_context_lost(s,g);}
JNIEXPORT jint JNICALL J(nativeEditable3DClose)(JNIEnv*e,jclass c,jlong s,jlong r,jlong d,jlong o){UNUSED;return es3_close(s,r,d,o);}
JNIEXPORT jlong JNICALL J(nativeEditable3DPrepareDiscard)(JNIEnv*e,jclass c,jlong s,jlong r,jlong d,jlong o){UNUSED;return es3_prepare_discard(s,r,d,o);}
JNIEXPORT jint JNICALL J(nativeEditable3DConfirmDiscard)(JNIEnv*e,jclass c,jlong s,jlong token,jboolean yes){UNUSED;return es3_discard(s,token,yes==JNI_TRUE);}
JNIEXPORT jlong JNICALL J(nativeEditable3DPrepareCloseRecovery)(JNIEnv*e,jclass c,jlong s,jlong r,jlong d,jlong o,jlong rejected){UNUSED;return es3_prepare_close_recovery(s,r,d,o,rejected);}
JNIEXPORT jint JNICALL J(nativeEditable3DConfirmCloseRecovery)(JNIEnv*e,jclass c,jlong s,jlong token,jboolean yes){UNUSED;return es3_confirm_close_recovery(s,token,yes==JNI_TRUE);}
JNIEXPORT jlongArray JNICALL J(nativeEditable3DInfo)(JNIEnv*e,jclass c,jlong s){
 (void)c;int64_t v[INFO];if(es3_info(s,v,INFO)!=0)return NULL;
 jlong out[INFO];for(size_t i=0;i<INFO;i++)out[i]=(jlong)v[i];jlongArray a=(*e)->NewLongArray(e,INFO);
 if(a){(*e)->SetLongArrayRegion(e,a,0,INFO,out);}return (*e)->ExceptionCheck(e)?NULL:a;
}
#if defined(EDIT3_HOST_TEST)
#include <stdlib.h>
#define T(n) Java_io_opencore_voxelpreview_EditableScene3DHostEgl_##n
extern int32_t es3_test_inject(int64_t,int64_t,int32_t,bool);
extern int32_t es3_test_snapshot(int64_t,int64_t,int32_t,uint8_t*,size_t);
JNIEXPORT jint JNICALL T(inject)(JNIEnv*e,jclass c,jlong s,jlong g,jint k,jboolean exit){UNUSED;return es3_test_inject(s,g,k,exit==JNI_TRUE);}
JNIEXPORT jbyteArray JNICALL T(snapshot)(JNIEnv*e,jclass c,jlong s,jlong g,jint kind){
 (void)c;if(kind<0||kind>2)return NULL;size_t n=160u*120u*(kind==2?4u:8u);
 uint8_t*p=malloc(n);if(!p)return NULL;if(es3_test_snapshot(s,g,kind,p,n)!=0){free(p);return NULL;}
 jbyteArray a=(*e)->NewByteArray(e,(jsize)n);if(a){(*e)->SetByteArrayRegion(e,a,0,(jsize)n,(const jbyte*)p);}free(p);return (*e)->ExceptionCheck(e)?NULL:a;
}
#endif
