/*
 * opencore clean-room compatibility ABI entry for external Android LWJGL3 packs
 * (Apache-2.0).
 *
 * External Android LWJGL3 runtime packs (downloaded at runtime, never bundled)
 * resolve EGL/input functions from libpojavexec.so by symbol name, analogous to
 * Minecraft's NarratorLinux resolving libflite.so. This file contains zero
 * third-party code: every export forwards directly into opencore_bridge.
 */
#include "opencore_bridge.h"
#include <stddef.h>
#include <stdint.h>

#define EXPORT __attribute__((visibility("default")))

EXPORT int pojavInit(void) { return opencore_egl_init(); }

EXPORT void *pojavCreateContext(void *share) { return opencore_egl_create_context(share); }

EXPORT void *pojavGetCurrentContext(void) { return opencore_egl_get_current_context(); }

EXPORT void pojavMakeCurrent(void *ctx) { opencore_egl_make_current(ctx); }

EXPORT void pojavTerminate(void) { opencore_egl_terminate(); }

EXPORT void pojavSetWindowHint(int hint, int value) { opencore_egl_set_window_hint(hint, value); }

EXPORT void pojavSwapBuffers(void *ctx) { opencore_egl_swap_buffers(ctx); }

EXPORT void pojavSwapInterval(int interval) { opencore_egl_swap_interval(interval); }

EXPORT void pojavStartPumping(void) { opencore_glfw_start_pumping(); }

EXPORT void pojavPumpEvents(long long window) { opencore_glfw_pump_events(window); }

EXPORT void pojavStopPumping(void) { opencore_glfw_stop_pumping(); }

EXPORT JNIEXPORT void JNICALL
Java_org_lwjgl_glfw_GLFW_nativeInitializeGLFWNativeBridge(JNIEnv *env, jclass cls) {
    int w = opencore_surface_width();
    int h = opencore_surface_height();
    if (w <= 0) w = 1280;
    if (h <= 0) h = 720;
    jfieldID fid_w = (*env)->GetStaticFieldID(env, cls, "mGLFWWindowWidth", "I");
    jfieldID fid_h = (*env)->GetStaticFieldID(env, cls, "mGLFWWindowHeight", "I");
    if (fid_w != NULL && fid_h != NULL) {
        (*env)->SetStaticIntField(env, cls, fid_w, (jint)w);
        (*env)->SetStaticIntField(env, cls, fid_h, (jint)h);
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
    }
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCharCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_CHAR, (long long)cb);
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCharModsCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_CHAR_MODS, (long long)cb);
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCursorEnterCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_CURSOR_ENTER, (long long)cb);
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCursorPosCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_CURSOR_POS, (long long)cb);
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetKeyCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_KEY, (long long)cb);
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetMouseButtonCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_MOUSE_BUTTON, (long long)cb);
}

EXPORT JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetScrollCallback(
    JNIEnv *env, jclass cls, jlong window, jlong cb) {
    (void)env;
    (void)cls;
    (void)window;
    return (jlong)opencore_glfw_set_callback(OC_CB_SCROLL, (long long)cb);
}

EXPORT JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetShowingWindow(
    JNIEnv *env, jclass cls, jlong window) {
    (void)env;
    (void)cls;
    opencore_glfw_set_showing_window((long long)window);
}

EXPORT JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nglfwGetCursorPos(
    JNIEnv *env, jclass cls, jlong window, jobject xpos, jobject ypos) {
    (void)cls;
    (void)window;
    double x = 0.0;
    double y = 0.0;
    opencore_glfw_get_cursor(&x, &y);
    if (xpos != NULL) {
        double *ptr = (double *)(*env)->GetDirectBufferAddress(env, xpos);
        if (ptr != NULL) *ptr = x;
    }
    if (ypos != NULL) {
        double *ptr = (double *)(*env)->GetDirectBufferAddress(env, ypos);
        if (ptr != NULL) *ptr = y;
    }
}

EXPORT JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nglfwGetCursorPosA(
    JNIEnv *env, jclass cls, jlong window, jdoubleArray xpos, jdoubleArray ypos) {
    (void)cls;
    (void)window;
    double x = 0.0;
    double y = 0.0;
    opencore_glfw_get_cursor(&x, &y);
    if (xpos != NULL && (*env)->GetArrayLength(env, xpos) > 0) {
        jdouble vx = (jdouble)x;
        (*env)->SetDoubleArrayRegion(env, xpos, 0, 1, &vx);
    }
    if (ypos != NULL && (*env)->GetArrayLength(env, ypos) > 0) {
        jdouble vy = (jdouble)y;
        (*env)->SetDoubleArrayRegion(env, ypos, 0, 1, &vy);
    }
}

EXPORT JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_glfwSetCursorPos(
    JNIEnv *env, jclass cls, jlong window, jdouble xpos, jdouble ypos) {
    (void)env;
    (void)cls;
    (void)window;
    opencore_glfw_set_cursor((double)xpos, (double)ypos);
}

EXPORT JNIEXPORT void JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeSendData(
    JNIEnv *env, jclass cls, jboolean is_android, jint type, jstring data) {
    (void)env;
    (void)cls;
    (void)is_android;
    (void)type;
    (void)data;
}

EXPORT JNIEXPORT jboolean JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeSetInputReady(
    JNIEnv *env, jclass cls, jboolean ready) {
    (void)env;
    (void)cls;
    return opencore_glfw_set_input_ready(ready == JNI_TRUE) ? JNI_TRUE : JNI_FALSE;
}

EXPORT JNIEXPORT jstring JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeClipboard(
    JNIEnv *env, jclass cls, jint action, jbyteArray copy) {
    (void)cls;
    (void)action;
    (void)copy;
    return (*env)->NewStringUTF(env, "");
}

EXPORT JNIEXPORT void JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeSetGrabbing(
    JNIEnv *env, jclass cls, jboolean grabbing) {
    (void)env;
    (void)cls;
    opencore_glfw_set_grabbing(grabbing == JNI_TRUE);
}

EXPORT JNIEXPORT void JNICALL
Java_org_lwjgl_opengl_PojavRendererInit_nativeInitGl4esInternals(
    JNIEnv *env, jclass cls, jobject function_provider) {
    (void)cls;
    void *set_gpa = NULL;
    void *set_fb = NULL;
    if (function_provider != NULL) {
        jclass fp_cls = (*env)->GetObjectClass(env, function_provider);
        if (fp_cls != NULL) {
            jmethodID get_addr = (*env)->GetMethodID(
                env, fp_cls, "getFunctionAddress", "(Ljava/lang/CharSequence;)J");
            if (get_addr != NULL) {
                jstring s_gpa = (*env)->NewStringUTF(env, "set_getprocaddress");
                jlong addr_gpa = (*env)->CallLongMethod(env, function_provider, get_addr, s_gpa);
                if (!(*env)->ExceptionCheck(env) && addr_gpa != 0) {
                    set_gpa = (void *)(uintptr_t)addr_gpa;
                } else {
                    (*env)->ExceptionClear(env);
                }
                if (s_gpa != NULL) (*env)->DeleteLocalRef(env, s_gpa);

                jstring s_fb = (*env)->NewStringUTF(env, "set_getmainfbsize");
                jlong addr_fb = (*env)->CallLongMethod(env, function_provider, get_addr, s_fb);
                if (!(*env)->ExceptionCheck(env) && addr_fb != 0) {
                    set_fb = (void *)(uintptr_t)addr_fb;
                } else {
                    (*env)->ExceptionClear(env);
                }
                if (s_fb != NULL) (*env)->DeleteLocalRef(env, s_fb);
            }
            (*env)->ExceptionClear(env);
            (*env)->DeleteLocalRef(env, fp_cls);
        }
    }
    opencore_egl_init_gl4es(set_gpa, set_fb);
}
