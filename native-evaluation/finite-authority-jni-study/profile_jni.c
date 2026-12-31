// Host diagnostic only, never normal A/F DSO nor Android.
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
extern void fs3_auth_profile_start(void);
extern void fs3_auth_profile_stop(void);
extern uint64_t fs3_auth_profile_count(int32_t);
#define J(n) Java_io_opencore_voxelpreview_AuthorityProfile_##n
JNIEXPORT void JNICALL J(start)(JNIEnv*e,jclass c){(void)e;(void)c;fs3_auth_profile_start();}
JNIEXPORT jlongArray JNICALL J(stop)(JNIEnv*e,jclass c){(void)c;fs3_auth_profile_stop();jlong v[6];for(int i=0;i<6;i++)v[i]=(jlong)fs3_auth_profile_count(i);jlongArray a=(*e)->NewLongArray(e,6);if(a)(*e)->SetLongArrayRegion(e,a,0,6,v);return (*e)->ExceptionCheck(e)?NULL:a;}
