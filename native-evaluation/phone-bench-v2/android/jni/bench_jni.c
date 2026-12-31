#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Rust owns the returned NUL-terminated UTF-8 buffer. */
extern char *opencore_bench_run_configured(int32_t profile, int32_t case_mask, int32_t multiplier);
extern void opencore_bench_free(char *report);

static void fail(JNIEnv *env, const char *message) {
    if ((*env)->ExceptionCheck(env)) return;
    jclass ex = (*env)->FindClass(env, "java/lang/IllegalStateException");
    if (ex) (*env)->ThrowNew(env, ex, message);
}

JNIEXPORT jstring JNICALL Java_com_wenjinglabs_opencorebench_adaptive_MainActivity_nativeRun(
    JNIEnv *env, jclass type, jint profile, jint caseMask, jint multiplier) {
    (void)type;
    if (profile != 0 && profile != 1) {
        fail(env, "Unknown benchmark profile");
        return NULL;
    }
    if (caseMask < 1 || caseMask > 511 || multiplier < 1 || multiplier > 4) {
        fail(env, "Invalid benchmark config range");
        return NULL;
    }
    char *report = opencore_bench_run_configured((int32_t)profile, (int32_t)caseMask, (int32_t)multiplier);
    if (!report) {
        fail(env, "Native benchmark returned no report");
        return NULL;
    }
    /* Refuse oversized output; NewStringUTF would misread standard UTF-8 for supplementary characters. */
    const size_t cap = 1024u * 1024u;
    size_t len = 0;
    while (len <= cap && report[len] != '\0') ++len;
    if (!len || len > cap) {
        opencore_bench_free(report);
        fail(env, "Invalid native benchmark report length");
        return NULL;
    }
    jbyteArray bytes = (*env)->NewByteArray(env, (jsize)len);
    if (bytes) (*env)->SetByteArrayRegion(env, bytes, 0, (jsize)len, (const jbyte *)report);
    opencore_bench_free(report);
    if (!bytes || (*env)->ExceptionCheck(env)) return NULL;
    jclass str = (*env)->FindClass(env, "java/lang/String");
    if (!str) return NULL;
    jmethodID ctor = (*env)->GetMethodID(env, str, "<init>", "([BLjava/lang/String;)V");
    if (!ctor) return NULL;
    jstring charset = (*env)->NewStringUTF(env, "UTF-8");
    if (!charset) return NULL;
    return (jstring)(*env)->NewObject(env, str, ctor, bytes, charset);
}
