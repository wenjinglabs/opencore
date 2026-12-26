// SPDX-License-Identifier: Apache-2.0
#include "io_opencore_openbridge_isa_IsaModule.h"
#include "io_opencore_openbridge_isa_ArrayModule.h"
#include "openbridge_isa.h"

static jbyteArray invalid(JNIEnv *env, const char *message) {
    jclass type = (*env)->FindClass(env, "java/lang/IllegalArgumentException");
    if (type) (*env)->ThrowNew(env, type, message);
    return NULL;
}

typedef int32_t (*Translate)(uint32_t, const uint8_t *, size_t, uint8_t *, size_t);

static jbyteArray translate(JNIEnv *env, jint source, jbyteArray input, Translate run) {
    if (!input || (source != OB_ISA_X64 && source != OB_ISA_ARM64))
        return invalid(env, "Expected source ISA 62 or 183 and a byte array");
    jsize len = (*env)->GetArrayLength(env, input);
    if (len <= 0 || len > OB_ISA_MAX_INPUT)
        return invalid(env, "Invalid function size");

    // Snapshot the Java array before Rust's validation and emission passes.
    uint8_t bytes[OB_ISA_MAX_INPUT], output[OB_ISA_MAX_OUTPUT];
    (*env)->GetByteArrayRegion(env, input, 0, len, (jbyte *)bytes);
    if ((*env)->ExceptionCheck(env)) return NULL;
    int32_t n = run((uint32_t)source, bytes, (size_t)len, output, sizeof output);
    if (n <= 0 || n > OB_ISA_MAX_OUTPUT)
        return invalid(env, "Unsupported function encoding");

    jbyteArray result = (*env)->NewByteArray(env, n);
    if (!result) return NULL;
    (*env)->SetByteArrayRegion(env, result, 0, n, (const jbyte *)output);
    return (*env)->ExceptionCheck(env) ? NULL : result;
}

JNIEXPORT jbyteArray JNICALL Java_io_opencore_openbridge_isa_IsaModule_translate(
        JNIEnv *env, jclass cls, jint source, jbyteArray input) {
    (void)cls;
    return translate(env, source, input, ob_isa_translate);
}

JNIEXPORT jbyteArray JNICALL Java_io_opencore_openbridge_isa_ArrayModule_translate(
        JNIEnv *env, jclass cls, jint source, jbyteArray input) {
    (void)cls;
    return translate(env, source, input, ob_isa_translate_array);
}
