// SPDX-License-Identifier: Apache-2.0
// Appended to exact prior scene jni.c, no caller-supplied raw EGL handles.
#define PRESENT_INFO 132
extern int64_t scene3_default_acquire(int64_t,int64_t,int32_t,int32_t);
extern int32_t scene3_present_default(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t);
extern int32_t scene3_default_retire(int64_t,int64_t,int64_t);
extern int32_t scene3_present_info(int64_t,int64_t*,size_t);
JNIEXPORT jlong JNICALL J(nativeSceneDefaultAcquire)(JNIEnv*e,jclass c,jlong s,jlong g,jint w,jint h){UNUSED;return scene3_default_acquire(s,g,w,h);}
JNIEXPORT jint JNICALL J(nativeScenePresentDefault)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong seq,jlong route,jlong completed){UNUSED;return scene3_present_default(s,g,r,seq,route,completed);}
JNIEXPORT jint JNICALL J(nativeSceneDefaultRetire)(JNIEnv*e,jclass c,jlong s,jlong g,jlong route){UNUSED;return scene3_default_retire(s,g,route);}
JNIEXPORT jlongArray JNICALL J(nativeScenePresentInfo)(JNIEnv*e,jclass c,jlong s){
 (void)c;int64_t v[PRESENT_INFO];if(scene3_present_info(s,v,PRESENT_INFO)!=0)return NULL;
 jlong out[PRESENT_INFO];for(size_t i=0;i<PRESENT_INFO;i++)out[i]=(jlong)v[i];
 jlongArray a=(*e)->NewLongArray(e,PRESENT_INFO);if(a)(*e)->SetLongArrayRegion(e,a,0,PRESENT_INFO,out);return (*e)->ExceptionCheck(e)?NULL:a;
}
#if defined(SCENE_HOST_TEST)
#define PRESENT_TEST(n) Java_io_opencore_voxelpreview_Scene3DPresentHostEgl_##n
extern int32_t scene3_test_present_inject(int64_t,int64_t,int64_t,int32_t);
extern int32_t scene3_test_present_color(int64_t,int64_t,int64_t,uint8_t*,size_t);
JNIEXPORT jint JNICALL PRESENT_TEST(inject)(JNIEnv*e,jclass c,jlong s,jlong g,jlong route,jint kind){UNUSED;return scene3_test_present_inject(s,g,route,kind);}
JNIEXPORT jbyteArray JNICALL PRESENT_TEST(color)(JNIEnv*e,jclass c,jlong s,jlong g,jlong route){
 (void)c;const size_t n=160u*120u*4u;uint8_t *p=malloc(n);if(!p)return NULL;
 if(scene3_test_present_color(s,g,route,p,n)!=0){free(p);return NULL;}
 jbyteArray b=(*e)->NewByteArray(e,(jsize)n);if(b)(*e)->SetByteArrayRegion(e,b,0,(jsize)n,(const jbyte*)p);free(p);return (*e)->ExceptionCheck(e)?NULL:b;
}
#endif
