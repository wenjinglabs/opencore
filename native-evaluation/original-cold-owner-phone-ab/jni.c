#include <jni.h>
#include <stdlib.h>
#include <stdatomic.h>
#include "cold_owner.h"
static atomic_flag active = ATOMIC_FLAG_INIT;
static jbyteArray refusal(JNIEnv *e,const char *klass,const char *msg){
 jclass c=(*e)->FindClass(e,klass);if(c){(*e)->ThrowNew(e,c,msg);(*e)->DeleteLocalRef(e,c);}return NULL;
}
JNIEXPORT jbyteArray JNICALL Java_io_opencore_coldownerbench_NativeColdOwner_nativeRun(JNIEnv *e,jclass c,jint profile){
 (void)c;
 if(profile!=1&&profile!=2)return refusal(e,"java/lang/IllegalArgumentException","unknown cold owner benchmark profile");
 if(atomic_flag_test_and_set_explicit(&active,memory_order_acquire))return refusal(e,"java/lang/IllegalStateException","cold owner benchmark busy");
 uint8_t *dst=malloc(COLD_OWNER_REPORT_CAP);if(!dst){atomic_flag_clear_explicit(&active,memory_order_release);return refusal(e,"java/lang/OutOfMemoryError","cold owner report buffer");}
 size_t n=0;int32_t rc=cold_owner_run((uint32_t)profile,dst,COLD_OWNER_REPORT_CAP,&n);
 if(rc!=0||n==0||n>COLD_OWNER_REPORT_CAP){
  free(dst);atomic_flag_clear_explicit(&active,memory_order_release);return refusal(e,"java/lang/IllegalStateException",rc==2?"cold owner benchmark busy":rc==3?"cold owner oracle or internal failure":"cold owner report unavailable");
 }
 jbyteArray out=(*e)->NewByteArray(e,(jsize)n);
 if(out)(*e)->SetByteArrayRegion(e,out,0,(jsize)n,(const jbyte *)dst);
 free(dst);atomic_flag_clear_explicit(&active,memory_order_release);
 if((*e)->ExceptionCheck(e)){if(out)(*e)->DeleteLocalRef(e,out);return NULL;}
 return out;
}
