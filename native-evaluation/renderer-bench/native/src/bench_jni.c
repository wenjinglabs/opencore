/* SPDX-License-Identifier: Apache-2.0 */
#include <jni.h>
#include <stdint.h>
#include <string.h>
extern char *renderer_bench_run(int32_t suite,int32_t profile);
extern void renderer_bench_free(char *owned);
JNIEXPORT jstring JNICALL Java_io_opencore_rendererbench_MainActivity_nativeRun
   (JNIEnv *env, jclass clazz, jint suite,jint profile) {
    (void)clazz;
    char *owned=renderer_bench_run((int32_t)suite,(int32_t)profile);
    if (!owned) {
        return (*env)->NewStringUTF(env,"{\"schema_version\":1,\"status\":\"error\",\"error\":\"native_null_report\"}");
    }
    jstring out=NULL;
    if (strnlen(owned,128*1024+1)<=128*1024) {
        out=(*env)->NewStringUTF(env,owned); /* native contract: ASCII JSON */
    } else {
        out=(*env)->NewStringUTF(env,"{\"schema_version\":1,\"status\":\"error\",\"error\":\"oversized_report\"}");
    }
    renderer_bench_free(owned); /* also frees if JNI OutOfMemoryError is pending */
    return out;
}
