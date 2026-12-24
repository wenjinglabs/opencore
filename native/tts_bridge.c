/*
 * opencore clean-room TTS bridge (Apache-2.0).
 *
 * Exports the four symbols Minecraft's NarratorLinux JNA binding looks up and
 * forwards spoken text into Kotlin's system TextToSpeech wrapper. Built into
 * both libflite.so and libfliteWrapper.so with no third-party Flite source.
 *
 * The Kotlin callback class/method is resolved and cached as a global ref in
 * JNI_OnLoad (never FindClass from a JNA/game thread).
 */
#include <jni.h>
#include <android/log.h>
#include <stddef.h>

#define TAG "opencore-tts"
#define EXPORT __attribute__((visibility("default")))

static JavaVM *g_vm = NULL;
static jclass g_callback_class = NULL;
static jmethodID g_callback_method = NULL;

static const char *const kCallbackClass = "io/opencore/core/FliteTts";
static const char *const kCallbackMethod = "onNativeSpeak";
static const char *const kCallbackSignature = "(Ljava/lang/String;)V";

EXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)reserved;
    if (g_vm != NULL) {
        return JNI_VERSION_1_6;
    }
    JNIEnv *env = NULL;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK || env == NULL) {
        return JNI_VERSION_1_6;
    }
    jclass local = (*env)->FindClass(env, kCallbackClass);
    if (local != NULL) {
        g_vm = vm;
        g_callback_class = (jclass)(*env)->NewGlobalRef(env, local);
        (*env)->DeleteLocalRef(env, local);
        if (g_callback_class != NULL) {
            g_callback_method =
                (*env)->GetStaticMethodID(env, g_callback_class, kCallbackMethod, kCallbackSignature);
            if ((*env)->ExceptionCheck(env)) {
                (*env)->ExceptionClear(env);
                g_callback_method = NULL;
            }
        }
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
    }
    return JNI_VERSION_1_6;
}

static void notify_java(const char *text) {
    if (g_vm == NULL || g_callback_class == NULL || g_callback_method == NULL || text == NULL) {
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
    jstring value = (*env)->NewStringUTF(env, text);
    if (value != NULL) {
        (*env)->CallStaticVoidMethod(env, g_callback_class, g_callback_method, value);
        (*env)->DeleteLocalRef(env, value);
    }
    if ((*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
    }
    if (attached) {
        (*g_vm)->DetachCurrentThread(g_vm);
    }
}

EXPORT int flite_init(void) { return 0; }

EXPORT void *register_cmu_us_kal16(void) {
    static int voice = 1;
    return &voice;
}

EXPORT void flite_text_to_speech(const char *text, void *voice, const char *type) {
    (void)voice;
    (void)type;
    notify_java(text);
}

/* text2speech 1.18.11+ (Minecraft 1.21.8) switched to the libflite synth ABI. */
static int g_dummy_utterance = 1;
static int g_dummy_wave = 1;

EXPORT void *flite_synth_text(const char *text, void *voice) {
    (void)voice;
    notify_java(text);
    return &g_dummy_utterance;
}

EXPORT void *utt_wave(void *utterance) {
    (void)utterance;
    return &g_dummy_wave;
}

EXPORT void play_wave(void *wave) { (void)wave; }

EXPORT void cst_wave_rescale(void *wave, int factor) {
    (void)wave;
    (void)factor;
}

EXPORT void delete_utterance(void *utterance) { (void)utterance; }

EXPORT void delete_wave(void *wave) { (void)wave; }
