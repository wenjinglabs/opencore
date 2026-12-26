/*
 * opencore clean-room JNI cache for libopencore_bridge.so (Apache-2.0).
 *
 * Caches the Kotlin log callback class/method in JNI_OnLoad so worker threads
 * never call FindClass from a non-Java thread.
 */
#include "opencore_bridge.h"
#include <android/log.h>
#include <stddef.h>

#define TAG "opencore-bridge"

static JavaVM *g_vm = NULL;
static jclass g_native_class = NULL;
static jmethodID g_on_log = NULL;

/* A translated ARM process can run on a device preferring x86_64. */
JNIEXPORT jstring JNICALL Java_io_opencore_core_Native_nativeAbi(JNIEnv *env, jobject instance) {
    (void)instance;
#if defined(__aarch64__)
    return (*env)->NewStringUTF(env, "arm64-v8a");
#elif defined(__x86_64__)
    return (*env)->NewStringUTF(env, "x86_64");
#else
#error Unsupported OpenCore Android ABI
#endif
}

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)reserved;
    if (g_vm != NULL) {
        /* Keep the Android ART JavaVM cached on initial load; never let
         * the embedded HotSpot JVM overwrite g_vm when loading compat shims. */
        return JNI_VERSION_1_6;
    }
    JNIEnv *env = NULL;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK || env == NULL) {
        return JNI_VERSION_1_6;
    }
    jclass local = (*env)->FindClass(env, "io/opencore/core/Native");
    if (local != NULL) {
        g_vm = vm;
        g_native_class = (jclass)(*env)->NewGlobalRef(env, local);
        (*env)->DeleteLocalRef(env, local);
        if (g_native_class != NULL) {
            g_on_log = (*env)->GetStaticMethodID(
                env, g_native_class, "onNativeLog", "(Ljava/lang/String;)V");
            if ((*env)->ExceptionCheck(env)) {
                (*env)->ExceptionClear(env);
                g_on_log = NULL;
            }
        }
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
    }
    return JNI_VERSION_1_6;
}

void opencore_emit_log(const char *line) {
    if (g_vm == NULL || g_native_class == NULL || g_on_log == NULL || line == NULL) {
        return;
    }
    JNIEnv *env = NULL;
    int attached = 0;
    jint rc = (*g_vm)->GetEnv(g_vm, (void **)&env, JNI_VERSION_1_6);
    if (rc == JNI_EDETACHED) {
        if ((*g_vm)->AttachCurrentThread(g_vm, &env, NULL) != JNI_OK) {
            return;
        }
        attached = 1;
    }
    if (env == NULL) {
        return;
    }
    jstring value = (*env)->NewStringUTF(env, line);
    if (value != NULL) {
        (*env)->CallStaticVoidMethod(env, g_native_class, g_on_log, value);
        (*env)->DeleteLocalRef(env, value);
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
    }
    if (attached) {
        (*g_vm)->DetachCurrentThread(g_vm);
    }
}
