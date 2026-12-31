// SPDX-License-Identifier: Apache-2.0
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#define INFO_LEN 64
#define JNI(name) Java_io_opencore_voxelpreview_EditableStreamingActivity_##name
#define BAD_INPUT -1
extern int64_t editable_open(const uint8_t*,size_t,bool,int32_t,int32_t);
extern int32_t editable_renderer_create(int64_t,int64_t);
extern int32_t editable_frame(int64_t,int64_t,float,float,float,float,float,bool,int32_t,int32_t);
extern int32_t editable_select(int64_t,int64_t,int32_t);
extern int32_t editable_edit(int64_t,int64_t,int64_t,int64_t,int64_t,int32_t);
extern int32_t editable_move(int64_t,int64_t,int64_t,int64_t,int64_t,int32_t,int32_t,int32_t);
extern int32_t editable_save(int64_t,int64_t,int64_t,int64_t,const uint8_t*,size_t);
extern int32_t editable_reconcile(int64_t,int64_t,int64_t,int64_t);
extern int32_t editable_discard(int64_t,int64_t,int64_t,int64_t,bool,int32_t,int32_t);
extern int32_t editable_release(int64_t,int64_t);
extern int32_t editable_context_lost(int64_t,int64_t);
extern int32_t editable_close(int64_t,int64_t,int64_t);
extern int64_t editable_prepare_abandon(int64_t,int64_t,int64_t);
extern int32_t editable_abandon(int64_t,int64_t,bool);
extern int32_t editable_info(int64_t,int64_t*,size_t);
// Framework-only app Context. No user-supplied path, URI or descriptor.
// Java owns the trusted app Context; obtain its application storage
// directory and immediately anchor with Rust's no-follow directory open.
JNIEXPORT jlong JNICALL JNI(nativeEditableOpen)(JNIEnv *e,jclass c,jobject context,jboolean create,jint x,jint z){
    (void)c;
    if(!context)return BAD_INPUT;
    jclass cc=(*e)->FindClass(e,"android/content/Context");
    if(!cc)return BAD_INPUT;
    if(!(*e)->IsInstanceOf(e,context,cc))return BAD_INPUT;
    jmethodID getapp=(*e)->GetMethodID(e,cc,"getApplicationContext","()Landroid/content/Context;");
    if(!getapp)return BAD_INPUT;
    jobject app=(*e)->CallObjectMethod(e,context,getapp);
    if((*e)->ExceptionCheck(e)||!app)return BAD_INPUT;
    jmethodID getfiles=(*e)->GetMethodID(e,cc,"getFilesDir","()Ljava/io/File;");
    if(!getfiles)return BAD_INPUT;
    jobject file=(*e)->CallObjectMethod(e,app,getfiles);
    if((*e)->ExceptionCheck(e)||!file)return BAD_INPUT;
    jclass fc=(*e)->FindClass(e,"java/io/File");
    if(!fc)return BAD_INPUT;
    jmethodID absolute=(*e)->GetMethodID(e,fc,"getAbsolutePath","()Ljava/lang/String;");
    if(!absolute)return BAD_INPUT;
    jstring path=(jstring)(*e)->CallObjectMethod(e,file,absolute);
    if((*e)->ExceptionCheck(e)||!path)return BAD_INPUT;
    jsize n=(*e)->GetStringUTFLength(e,path);
    if((*e)->ExceptionCheck(e)||n<=0||n>4096)return BAD_INPUT;
    const char *p=(*e)->GetStringUTFChars(e,path,NULL);
    if(!p)return BAD_INPUT;
    // App filesDir uses ASCII Android private sandbox path. Any malformed
    // modified UTF8 is rejected by Rust rather than guessed/rewritten.
    jlong result=(jlong)editable_open((const uint8_t*)p,(size_t)n,create==JNI_TRUE,x,z);
    (*e)->ReleaseStringUTFChars(e,path,p);
    return result;
}
JNIEXPORT jint JNICALL JNI(nativeEditableRendererCreate)(JNIEnv *e,jclass c,jlong s,jlong g){(void)e;(void)c;return editable_renderer_create(s,g);}
JNIEXPORT jint JNICALL JNI(nativeEditableFrame)(JNIEnv *e,jclass c,jlong s,jlong g,jfloat dt,jfloat x,jfloat z,jfloat y,jfloat p,jboolean jump,jint w,jint h){(void)e;(void)c;return editable_frame(s,g,dt,x,z,y,p,jump==JNI_TRUE,w,h);}
JNIEXPORT jint JNICALL JNI(nativeEditableSelect)(JNIEnv *e,jclass c,jlong s,jlong g,jint m){(void)e;(void)c;return editable_select(s,g,m);}
JNIEXPORT jint JNICALL JNI(nativeEditableEdit)(JNIEnv *e,jclass c,jlong s,jlong g,jlong r,jlong o,jlong w,jint a){(void)e;(void)c;return editable_edit(s,g,r,o,w,a);}
JNIEXPORT jint JNICALL JNI(nativeEditableMove)(JNIEnv *e,jclass c,jlong s,jlong g,jlong r,jlong o,jlong w,jint x,jint z,jint m){(void)e;(void)c;return editable_move(s,g,r,o,w,x,z,m);}
JNIEXPORT jint JNICALL JNI(nativeEditableSave)(JNIEnv *e,jclass c,jlong s,jlong g,jlong r,jlong o,jbyteArray digest){
    (void)c;if(!digest||(*e)->GetArrayLength(e,digest)!=32)return BAD_INPUT;
    jbyte b[32];(*e)->GetByteArrayRegion(e,digest,0,32,b);
    if((*e)->ExceptionCheck(e))return BAD_INPUT;
    return editable_save(s,g,r,o,(const uint8_t*)b,32);
}
JNIEXPORT jint JNICALL JNI(nativeEditableReconcile)(JNIEnv *e,jclass c,jlong s,jlong g,jlong r,jlong o){(void)e;(void)c;return editable_reconcile(s,g,r,o);}
JNIEXPORT jint JNICALL JNI(nativeEditableDiscardReopen)(JNIEnv *e,jclass c,jlong s,jlong g,jlong r,jlong o,jboolean confirm,jint x,jint z){(void)e;(void)c;return editable_discard(s,g,r,o,confirm==JNI_TRUE,x,z);}
JNIEXPORT jint JNICALL JNI(nativeEditableRelease)(JNIEnv *e,jclass c,jlong s,jlong g){(void)e;(void)c;return editable_release(s,g);}
JNIEXPORT jint JNICALL JNI(nativeEditableContextLost)(JNIEnv *e,jclass c,jlong s,jlong g){(void)e;(void)c;return editable_context_lost(s,g);}
JNIEXPORT jint JNICALL JNI(nativeEditableClose)(JNIEnv *e,jclass c,jlong s,jlong r,jlong o){(void)e;(void)c;return editable_close(s,r,o);}
JNIEXPORT jlong JNICALL JNI(nativeEditablePrepareAbandon)(JNIEnv *e,jclass c,jlong s,jlong r,jlong o){(void)e;(void)c;return editable_prepare_abandon(s,r,o);}
JNIEXPORT jint JNICALL JNI(nativeEditableAbandon)(JNIEnv *e,jclass c,jlong s,jlong t,jboolean confirm){(void)e;(void)c;return editable_abandon(s,t,confirm==JNI_TRUE);}
JNIEXPORT jlongArray JNICALL JNI(nativeEditableInfo)(JNIEnv *e,jclass c,jlong s){
    (void)c;int64_t vals[INFO_LEN];if(editable_info(s,vals,INFO_LEN)!=0)return NULL;
    jlong out[INFO_LEN];for(size_t i=0;i<INFO_LEN;i++)out[i]=(jlong)vals[i];
    jlongArray a=(*e)->NewLongArray(e,INFO_LEN);if(a)(*e)->SetLongArrayRegion(e,a,0,INFO_LEN,out);
    return (*e)->ExceptionCheck(e)?NULL:a;
}
