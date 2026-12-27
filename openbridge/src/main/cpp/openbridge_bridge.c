/*
 * openbridge native relay (Apache-2.0).
 *
 * The library is loaded twice in the same process:
 *   1. by Android ART (OpenBridgeRuntime) -> caches the ART JavaVM and ArtBridge;
 *   2. by the embedded HotSpot game JVM (OpenBridgeAgent) -> exports JNI
 *      methods called by io.opencore.openbridge.NativeMethods.
 *
 * No JNIEnv/JavaVM is ever shared between the two VMs: every cross-VM call
 * attaches the current thread to the target VM explicitly. HotSpot API classes
 * are resolved per caller class loader so Fabric/Forge loader-isolated copies of
 * openbridge-api never receive objects from a different class loader.
 */
#include <jni.h>
#include <android/log.h>
#include <pthread.h>
#include <stdlib.h>
#include <stdatomic.h>
#include <time.h>
#include <string.h>

#define TAG "openbridge-native"

static JavaVM *g_art_vm = NULL;
static jclass g_art_bridge = NULL;
static jmethodID g_art_supports = NULL;
static jmethodID g_art_display_info = NULL;
static jmethodID g_art_game_exchange = NULL;
static jmethodID g_art_open_sensors = NULL;
static jmethodID g_art_close_sensors = NULL;
static jmethodID g_art_input_devices = NULL;
static jmethodID g_art_has_vibrator = NULL;
static jmethodID g_art_vibrate = NULL;
static jmethodID g_art_request_permissions = NULL;
static jmethodID g_art_open_microphone = NULL;
static jmethodID g_art_close_microphone = NULL;
static jmethodID g_art_camera_info = NULL;
static jmethodID g_art_take_photo = NULL;

static pthread_mutex_t g_listener_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t g_audio_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t g_permission_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t g_photo_lock = PTHREAD_MUTEX_INITIALIZER;

typedef struct ListenerEntry {
    int handle;
    JavaVM *vm;
    jobject listener; /* global ref in HotSpot */
    jclass sample_class;
    jclass sensor_type_class;
    jmethodID sample_ctor;
    jmethodID listener_on_changed;
    jmethodID sensor_type_values;
    struct ListenerEntry *next;
} ListenerEntry;

static ListenerEntry *g_listeners = NULL;

typedef struct AudioEntry {
    int handle;
    JavaVM *vm;
    jobject listener; /* global ref in HotSpot */
    jclass chunk_class;
    jmethodID chunk_ctor;
    jmethodID on_audio;
    struct AudioEntry *next;
} AudioEntry;

static AudioEntry *g_audio_entries = NULL;

typedef struct PermissionEntry {
    int id;
    JavaVM *vm;
    jobject callback; /* global ref in HotSpot */
    jclass callback_class;
    jmethodID on_result;
    struct PermissionEntry *next;
} PermissionEntry;

static PermissionEntry *g_permissions = NULL;
static int g_next_permission_id = 1;

typedef struct PhotoEntry {
    int id;
    JavaVM *vm;
    jobject callback; /* global ref in HotSpot */
    jclass callback_class;
    jmethodID on_photo;
    jmethodID on_error;
    struct PhotoEntry *next;
} PhotoEntry;

static PhotoEntry *g_photos = NULL;
static int g_next_photo_id = 1;

static void remove_and_fail_photo(JNIEnv *env, int id, const char *code, const char *message);

static void clear_exception(JNIEnv *env) {
    if (env != NULL && (*env)->ExceptionCheck(env)) {
        (*env)->ExceptionClear(env);
    }
}

static ListenerEntry *find_listener_locked(int handle) {
    ListenerEntry *entry = g_listeners;
    while (entry != NULL) {
        if (entry->handle == handle) return entry;
        entry = entry->next;
    }
    return NULL;
}

static void destroy_listener_entry(JNIEnv *env, ListenerEntry *entry) {
    if (entry == NULL) return;
    if (env != NULL) {
        if (entry->sample_class != NULL) (*env)->DeleteGlobalRef(env, entry->sample_class);
        if (entry->sensor_type_class != NULL) (*env)->DeleteGlobalRef(env, entry->sensor_type_class);
        if (entry->listener != NULL) (*env)->DeleteGlobalRef(env, entry->listener);
    }
    free(entry);
}

static JNIEnv *attach_art(int *attached) {
    *attached = 0;
    if (g_art_vm == NULL) return NULL;
    JNIEnv *env = NULL;
    jint rc = (*g_art_vm)->GetEnv(g_art_vm, (void **)&env, JNI_VERSION_1_6);
    if (rc == JNI_EDETACHED) {
        if ((*g_art_vm)->AttachCurrentThread(g_art_vm, &env, NULL) != JNI_OK) {
            return NULL;
        }
        *attached = 1;
    }
    return env;
}

static void detach_art(int attached) {
    if (attached && g_art_vm != NULL) {
        (*g_art_vm)->DetachCurrentThread(g_art_vm);
    }
}

static int init_listener_entry(JNIEnv *env, ListenerEntry *entry) {
    jclass local_sample = (*env)->FindClass(env, "io/opencore/openbridge/SensorSample");
    jclass local_type = (*env)->FindClass(env, "io/opencore/openbridge/SensorType");
    jclass local_listener = (*env)->FindClass(env, "io/opencore/openbridge/SensorListener");
    if (local_sample == NULL || local_type == NULL || local_listener == NULL) {
        clear_exception(env);
        if (local_sample != NULL) (*env)->DeleteLocalRef(env, local_sample);
        if (local_type != NULL) (*env)->DeleteLocalRef(env, local_type);
        if (local_listener != NULL) (*env)->DeleteLocalRef(env, local_listener);
        return 0;
    }
    entry->sample_class = (jclass)(*env)->NewGlobalRef(env, local_sample);
    entry->sensor_type_class = (jclass)(*env)->NewGlobalRef(env, local_type);
    entry->sample_ctor = (*env)->GetMethodID(
        env, local_sample, "<init>",
        "(Lio/opencore/openbridge/SensorType;J[F)V");
    entry->listener_on_changed = (*env)->GetMethodID(
        env, local_listener, "onSensorChanged",
        "(Lio/opencore/openbridge/SensorSample;)V");
    entry->sensor_type_values = (*env)->GetStaticMethodID(
        env, local_type, "values",
        "()[Lio/opencore/openbridge/SensorType;");
    (*env)->DeleteLocalRef(env, local_sample);
    (*env)->DeleteLocalRef(env, local_type);
    (*env)->DeleteLocalRef(env, local_listener);
    if (entry->sample_class == NULL || entry->sensor_type_class == NULL ||
        entry->sample_ctor == NULL || entry->listener_on_changed == NULL ||
        entry->sensor_type_values == NULL) {
        clear_exception(env);
        return 0;
    }
    return 1;
}

static void art_native_sensor_event(
    JNIEnv *art_env,
    jclass clazz,
    jint handle,
    jint type_ordinal,
    jlong timestamp_nanos,
    jfloatArray values) {
    (void)clazz;
    pthread_mutex_lock(&g_listener_lock);
    ListenerEntry *probe = find_listener_locked(handle);
    JavaVM *vm = probe != NULL ? probe->vm : NULL;
    pthread_mutex_unlock(&g_listener_lock);
    if (vm == NULL) return;

    JNIEnv *hs_env = NULL;
    int attached = 0;
    jint rc = (*vm)->GetEnv(vm, (void **)&hs_env, JNI_VERSION_1_6);
    if (rc == JNI_EDETACHED) {
        if ((*vm)->AttachCurrentThread(vm, &hs_env, NULL) != JNI_OK) return;
        attached = 1;
    }
    if (hs_env == NULL) return;

    pthread_mutex_lock(&g_listener_lock);
    probe = find_listener_locked(handle);
    jobject listener_pin = NULL;
    jclass sample_class_pin = NULL;
    jclass type_class_pin = NULL;
    jmethodID sample_ctor = NULL;
    jmethodID on_changed = NULL;
    jmethodID values_method = NULL;
    if (probe != NULL) {
        listener_pin = (*hs_env)->NewGlobalRef(hs_env, probe->listener);
        sample_class_pin = (jclass)(*hs_env)->NewGlobalRef(hs_env, probe->sample_class);
        type_class_pin = (jclass)(*hs_env)->NewGlobalRef(hs_env, probe->sensor_type_class);
        sample_ctor = probe->sample_ctor;
        on_changed = probe->listener_on_changed;
        values_method = probe->sensor_type_values;
    }
    pthread_mutex_unlock(&g_listener_lock);
    if (listener_pin == NULL || sample_class_pin == NULL || type_class_pin == NULL) {
        if (listener_pin != NULL) (*hs_env)->DeleteGlobalRef(hs_env, listener_pin);
        if (sample_class_pin != NULL) (*hs_env)->DeleteGlobalRef(hs_env, sample_class_pin);
        if (type_class_pin != NULL) (*hs_env)->DeleteGlobalRef(hs_env, type_class_pin);
        if (attached) (*vm)->DetachCurrentThread(vm);
        return;
    }

    jsize value_count = values != NULL ? (*art_env)->GetArrayLength(art_env, values) : 0;
    jfloat *buffer = NULL;
    if (value_count > 0) {
        buffer = (jfloat *)malloc((size_t)value_count * sizeof(jfloat));
        if (buffer == NULL) {
            (*hs_env)->DeleteGlobalRef(hs_env, listener_pin);
            (*hs_env)->DeleteGlobalRef(hs_env, sample_class_pin);
            (*hs_env)->DeleteGlobalRef(hs_env, type_class_pin);
            if (attached) (*vm)->DetachCurrentThread(vm);
            return;
        }
        (*art_env)->GetFloatArrayRegion(art_env, values, 0, value_count, buffer);
    }
    jfloatArray hs_values = (*hs_env)->NewFloatArray(hs_env, value_count);
    if (hs_values != NULL && value_count > 0) {
        (*hs_env)->SetFloatArrayRegion(hs_env, hs_values, 0, value_count, buffer);
    }
    free(buffer);

    jobjectArray constants = (jobjectArray)(*hs_env)->CallStaticObjectMethod(
        hs_env, type_class_pin, values_method);
    jobject sensor_type = NULL;
    if (constants != NULL) {
        jsize count = (*hs_env)->GetArrayLength(hs_env, constants);
        if (type_ordinal >= 0 && type_ordinal < count) {
            sensor_type = (*hs_env)->GetObjectArrayElement(hs_env, constants, type_ordinal);
        }
    }
    if (sensor_type != NULL && hs_values != NULL) {
        jobject sample = (*hs_env)->NewObject(
            hs_env, sample_class_pin, sample_ctor, sensor_type,
            timestamp_nanos, hs_values);
        if (sample != NULL) {
            (*hs_env)->CallVoidMethod(hs_env, listener_pin, on_changed, sample);
            (*hs_env)->DeleteLocalRef(hs_env, sample);
        }
    }
    clear_exception(hs_env);
    if (sensor_type != NULL) (*hs_env)->DeleteLocalRef(hs_env, sensor_type);
    if (constants != NULL) (*hs_env)->DeleteLocalRef(hs_env, constants);
    if (hs_values != NULL) (*hs_env)->DeleteLocalRef(hs_env, hs_values);
    (*hs_env)->DeleteGlobalRef(hs_env, listener_pin);
    (*hs_env)->DeleteGlobalRef(hs_env, sample_class_pin);
    (*hs_env)->DeleteGlobalRef(hs_env, type_class_pin);
    if (attached) (*vm)->DetachCurrentThread(vm);
}

static AudioEntry *find_audio_locked(int handle) {
    AudioEntry *entry = g_audio_entries;
    while (entry != NULL) {
        if (entry->handle == handle) return entry;
        entry = entry->next;
    }
    return NULL;
}

static void destroy_audio_entry(JNIEnv *env, AudioEntry *entry) {
    if (entry == NULL) return;
    if (env != NULL) {
        if (entry->chunk_class != NULL) (*env)->DeleteGlobalRef(env, entry->chunk_class);
        if (entry->listener != NULL) (*env)->DeleteGlobalRef(env, entry->listener);
    }
    free(entry);
}

static int init_audio_entry(JNIEnv *env, AudioEntry *entry, jobject listener) {
    entry->listener = (*env)->NewGlobalRef(env, listener);
    if (entry->listener == NULL) return 0;
    jclass local_chunk = (*env)->FindClass(env, "io/opencore/openbridge/AudioChunk");
    jclass local_listener = (*env)->FindClass(env, "io/opencore/openbridge/AudioListener");
    if (local_chunk == NULL || local_listener == NULL) {
        clear_exception(env);
        if (local_chunk != NULL) (*env)->DeleteLocalRef(env, local_chunk);
        if (local_listener != NULL) (*env)->DeleteLocalRef(env, local_listener);
        return 0;
    }
    entry->chunk_class = (jclass)(*env)->NewGlobalRef(env, local_chunk);
    entry->chunk_ctor = (*env)->GetMethodID(
        env, local_chunk, "<init>", "(JII[B)V");
    entry->on_audio = (*env)->GetMethodID(
        env, local_listener, "onAudioData",
        "(Lio/opencore/openbridge/AudioChunk;)V");
    (*env)->DeleteLocalRef(env, local_chunk);
    (*env)->DeleteLocalRef(env, local_listener);
    if (entry->chunk_class == NULL || entry->chunk_ctor == NULL || entry->on_audio == NULL) {
        clear_exception(env);
        return 0;
    }
    return 1;
}

static void art_native_audio_data(
    JNIEnv *art_env,
    jclass clazz,
    jint handle,
    jlong timestamp_nanos,
    jint sample_rate,
    jint channels,
    jbyteArray pcm) {
    (void)clazz;
    pthread_mutex_lock(&g_audio_lock);
    AudioEntry *probe = find_audio_locked(handle);
    JavaVM *vm = probe != NULL ? probe->vm : NULL;
    pthread_mutex_unlock(&g_audio_lock);
    if (vm == NULL) return;

    JNIEnv *hs_env = NULL;
    int attached = 0;
    jint rc = (*vm)->GetEnv(vm, (void **)&hs_env, JNI_VERSION_1_6);
    if (rc == JNI_EDETACHED) {
        if ((*vm)->AttachCurrentThread(vm, &hs_env, NULL) != JNI_OK) return;
        attached = 1;
    }
    if (hs_env == NULL) return;

    pthread_mutex_lock(&g_audio_lock);
    probe = find_audio_locked(handle);
    jobject listener_pin = NULL;
    jclass chunk_pin = NULL;
    jmethodID ctor = NULL;
    jmethodID on_audio = NULL;
    if (probe != NULL) {
        listener_pin = (*hs_env)->NewGlobalRef(hs_env, probe->listener);
        chunk_pin = (jclass)(*hs_env)->NewGlobalRef(hs_env, probe->chunk_class);
        ctor = probe->chunk_ctor;
        on_audio = probe->on_audio;
    }
    pthread_mutex_unlock(&g_audio_lock);
    if (listener_pin == NULL || chunk_pin == NULL) {
        if (listener_pin != NULL) (*hs_env)->DeleteGlobalRef(hs_env, listener_pin);
        if (chunk_pin != NULL) (*hs_env)->DeleteGlobalRef(hs_env, chunk_pin);
        if (attached) (*vm)->DetachCurrentThread(vm);
        return;
    }

    jsize length = pcm != NULL ? (*art_env)->GetArrayLength(art_env, pcm) : 0;
    jbyte *buffer = NULL;
    if (length > 0) {
        buffer = (jbyte *)malloc((size_t)length);
        if (buffer == NULL) {
            (*hs_env)->DeleteGlobalRef(hs_env, listener_pin);
            (*hs_env)->DeleteGlobalRef(hs_env, chunk_pin);
            if (attached) (*vm)->DetachCurrentThread(vm);
            return;
        }
        (*art_env)->GetByteArrayRegion(art_env, pcm, 0, length, buffer);
    }
    jbyteArray hs_pcm = (*hs_env)->NewByteArray(hs_env, length);
    if (hs_pcm != NULL && length > 0) {
        (*hs_env)->SetByteArrayRegion(hs_env, hs_pcm, 0, length, buffer);
    }
    free(buffer);
    if (hs_pcm != NULL) {
        jobject chunk = (*hs_env)->NewObject(
            hs_env, chunk_pin, ctor, timestamp_nanos, sample_rate, channels, hs_pcm);
        if (chunk != NULL) {
            (*hs_env)->CallVoidMethod(hs_env, listener_pin, on_audio, chunk);
            (*hs_env)->DeleteLocalRef(hs_env, chunk);
        }
        (*hs_env)->DeleteLocalRef(hs_env, hs_pcm);
    }
    clear_exception(hs_env);
    (*hs_env)->DeleteGlobalRef(hs_env, listener_pin);
    (*hs_env)->DeleteGlobalRef(hs_env, chunk_pin);
    if (attached) (*vm)->DetachCurrentThread(vm);
}

static void art_native_permission_result(
    JNIEnv *art_env,
    jclass clazz,
    jint id,
    jboolean granted) {
    (void)art_env;
    (void)clazz;
    pthread_mutex_lock(&g_permission_lock);
    PermissionEntry **cursor = &g_permissions;
    PermissionEntry *entry = NULL;
    while (*cursor != NULL) {
        if ((*cursor)->id == id) {
            entry = *cursor;
            *cursor = entry->next;
            break;
        }
        cursor = &(*cursor)->next;
    }
    pthread_mutex_unlock(&g_permission_lock);
    if (entry == NULL) return;

    JNIEnv *hs_env = NULL;
    int attached = 0;
    jint rc = (*entry->vm)->GetEnv(entry->vm, (void **)&hs_env, JNI_VERSION_1_6);
    if (rc == JNI_EDETACHED) {
        if ((*entry->vm)->AttachCurrentThread(entry->vm, &hs_env, NULL) == JNI_OK) {
            attached = 1;
        }
    }
    if (hs_env != NULL) {
        (*hs_env)->CallVoidMethod(hs_env, entry->callback, entry->on_result, granted);
        clear_exception(hs_env);
        if (entry->callback_class != NULL) {
            (*hs_env)->DeleteGlobalRef(hs_env, entry->callback_class);
        }
        if (entry->callback != NULL) {
            (*hs_env)->DeleteGlobalRef(hs_env, entry->callback);
        }
        if (attached) (*entry->vm)->DetachCurrentThread(entry->vm);
    }
    free(entry);
}

static void remove_and_fail_photo(JNIEnv *env, int id, const char *code, const char *message) {
    pthread_mutex_lock(&g_photo_lock);
    PhotoEntry **cursor = &g_photos;
    PhotoEntry *removed = NULL;
    while (*cursor != NULL) {
        if ((*cursor)->id == id) {
            removed = *cursor;
            *cursor = removed->next;
            break;
        }
        cursor = &(*cursor)->next;
    }
    pthread_mutex_unlock(&g_photo_lock);
    if (removed == NULL) return;
    jstring hs_code = (*env)->NewStringUTF(env, code != NULL ? code : "CAPTURE_FAILED");
    jstring hs_message = (*env)->NewStringUTF(env, message != NULL ? message : "");
    if (hs_code != NULL && hs_message != NULL) {
        (*env)->CallVoidMethod(env, removed->callback, removed->on_error, hs_code, hs_message);
    }
    clear_exception(env);
    if (hs_code != NULL) (*env)->DeleteLocalRef(env, hs_code);
    if (hs_message != NULL) (*env)->DeleteLocalRef(env, hs_message);
    if (removed->callback_class != NULL) (*env)->DeleteGlobalRef(env, removed->callback_class);
    if (removed->callback != NULL) (*env)->DeleteGlobalRef(env, removed->callback);
    free(removed);
}

static void art_native_photo_result(
    JNIEnv *art_env,
    jclass clazz,
    jint id,
    jboolean success,
    jbyteArray jpeg,
    jint width,
    jint height,
    jlong timestamp_nanos,
    jstring error) {
    (void)clazz;
    pthread_mutex_lock(&g_photo_lock);
    PhotoEntry **cursor = &g_photos;
    PhotoEntry *entry = NULL;
    while (*cursor != NULL) {
        if ((*cursor)->id == id) {
            entry = *cursor;
            *cursor = entry->next;
            break;
        }
        cursor = &(*cursor)->next;
    }
    pthread_mutex_unlock(&g_photo_lock);
    if (entry == NULL) return;

    JNIEnv *hs_env = NULL;
    int attached = 0;
    jint rc = (*entry->vm)->GetEnv(entry->vm, (void **)&hs_env, JNI_VERSION_1_6);
    if (rc == JNI_EDETACHED) {
        if ((*entry->vm)->AttachCurrentThread(entry->vm, &hs_env, NULL) == JNI_OK) {
            attached = 1;
        }
    }
    if (hs_env == NULL) {
        free(entry);
        return;
    }
    if (success) {
        jsize length = jpeg != NULL ? (*art_env)->GetArrayLength(art_env, jpeg) : 0;
        jbyte *buffer = NULL;
        if (length > 0) {
            buffer = (jbyte *)malloc((size_t)length);
            if (buffer != NULL) {
                (*art_env)->GetByteArrayRegion(art_env, jpeg, 0, length, buffer);
            }
        }
        jbyteArray hs_jpeg = (*hs_env)->NewByteArray(hs_env, length);
        if (hs_jpeg != NULL && buffer != NULL && length > 0) {
            (*hs_env)->SetByteArrayRegion(hs_env, hs_jpeg, 0, length, buffer);
        }
        free(buffer);
        if (hs_jpeg != NULL) {
            (*hs_env)->CallVoidMethod(
                hs_env, entry->callback, entry->on_photo,
                hs_jpeg, width, height, timestamp_nanos);
            (*hs_env)->DeleteLocalRef(hs_env, hs_jpeg);
        }
    } else {
        const char *raw = error != NULL ? (*art_env)->GetStringUTFChars(art_env, error, NULL) : NULL;
        const char *message = raw != NULL ? raw : "";
        const char *separator = strchr(message, '|');
        char *code = NULL;
        if (separator != NULL) {
            size_t code_length = (size_t)(separator - message);
            code = (char *)malloc(code_length + 1);
            if (code != NULL) {
                memcpy(code, message, code_length);
                code[code_length] = '\0';
            }
            message = separator + 1;
        }
        jstring hs_code = (*hs_env)->NewStringUTF(
            hs_env, code != NULL ? code : "CAPTURE_FAILED");
        jstring hs_message = (*hs_env)->NewStringUTF(hs_env, message);
        if (hs_code != NULL && hs_message != NULL) {
            (*hs_env)->CallVoidMethod(
                hs_env, entry->callback, entry->on_error, hs_code, hs_message);
        }
        if (hs_code != NULL) (*hs_env)->DeleteLocalRef(hs_env, hs_code);
        if (hs_message != NULL) (*hs_env)->DeleteLocalRef(hs_env, hs_message);
        free(code);
        if (raw != NULL) (*art_env)->ReleaseStringUTFChars(art_env, error, raw);
    }
    clear_exception(hs_env);
    if (entry->callback_class != NULL) {
        (*hs_env)->DeleteGlobalRef(hs_env, entry->callback_class);
    }
    if (entry->callback != NULL) {
        (*hs_env)->DeleteGlobalRef(hs_env, entry->callback);
    }
    if (attached) (*entry->vm)->DetachCurrentThread(entry->vm);
    free(entry);
}

/* Read-only, demand-driven scene exchange. Low five bits carry the scene, followed by an optional LAN port.
 * The last sample expires during long frames, loading, and JVM shutdown. */
static _Atomic uint64_t scene_stamp, scene_interest, publish_requested, retry_requested;

static uint64_t scene_ms(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * 1000 + now.tv_nsec / 1000000;
}

static jint art_scene(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    uint64_t now = scene_ms();
    atomic_store(&scene_interest, now);
    uint64_t value = atomic_load(&scene_stamp);
    return now - (value >> 21) < 1200 ? (jint)(value & 0x1fffffu) : 0;
}

static jboolean art_request_publish(JNIEnv *env, jclass cls) {
    int snapshot = art_scene(env, cls);
    int scene = snapshot & 31;
    if (snapshot >> 5 || (scene != 2 && scene != 3 && scene != 5 && scene != 6)) return JNI_FALSE;
    atomic_store(&publish_requested, scene_ms());
    return JNI_TRUE;
}

JNIEXPORT jboolean JNICALL Java_io_opencore_openbridge_NativeMethods_nativeTakePublishRequest(
        JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    uint64_t requested = atomic_exchange(&publish_requested, 0);
    return requested && scene_ms() - requested < 2500;
}

/* A foreground tap can only retry the original Quick Play destination. No address or
 * credentials cross the Android/game VM boundary here. Skip known login denials. */
static jboolean art_request_retry(JNIEnv *env, jclass cls) {
    if ((art_scene(env, cls) & 31) != 8) return JNI_FALSE;
    atomic_store(&retry_requested, scene_ms());
    return JNI_TRUE;
}

JNIEXPORT jboolean JNICALL Java_io_opencore_openbridge_NativeMethods_nativeTakeRetryRequest(
        JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    uint64_t requested = atomic_exchange(&retry_requested, 0);
    return requested && scene_ms() - requested < 2500;
}

JNIEXPORT jboolean JNICALL Java_io_opencore_openbridge_NativeMethods_nativeWantsScene(
        JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    uint64_t last = atomic_load(&scene_interest);
    return last && scene_ms() - last < 1600;
}

JNIEXPORT void JNICALL Java_io_opencore_openbridge_NativeMethods_nativePublishScene(
        JNIEnv *env, jclass cls, jint value, jint port) {
    (void)env; (void)cls;
    if (port < 1024 || port > 65535) port = 0;
    if ((value >= 0 && value <= 11) || value == 20 || value == 23)
        atomic_store(&scene_stamp, (scene_ms() << 21) | ((unsigned)port << 5) | (unsigned)value);
}

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)reserved;
    if (g_art_vm != NULL) {
        /* HotSpot loading the same library: keep ART's cached JavaVM. */
        return JNI_VERSION_1_6;
    }
    JNIEnv *env = NULL;
    if ((*vm)->GetEnv(vm, (void **)&env, JNI_VERSION_1_6) != JNI_OK || env == NULL) {
        return JNI_VERSION_1_6;
    }
    jclass local = (*env)->FindClass(env, "io/opencore/openbridge/ArtBridge");
    if (local == NULL) {
        clear_exception(env);
        return JNI_VERSION_1_6;
    }
    g_art_bridge = (jclass)(*env)->NewGlobalRef(env, local);
    (*env)->DeleteLocalRef(env, local);
    if (g_art_bridge == NULL) return JNI_VERSION_1_6;
    g_art_supports = (*env)->GetStaticMethodID(
        env, g_art_bridge, "supports", "(Ljava/lang/String;)Z");
    g_art_game_exchange = (*env)->GetStaticMethodID(env, g_art_bridge, "gameExchange", "([I)[I");
    if (g_art_game_exchange == NULL) clear_exception(env);
    g_art_display_info = (*env)->GetStaticMethodID(
        env, g_art_bridge, "displayInfo", "()[F");
    g_art_open_sensors = (*env)->GetStaticMethodID(
        env, g_art_bridge, "openSensors", "([I)I");
    g_art_close_sensors = (*env)->GetStaticMethodID(
        env, g_art_bridge, "closeSensors", "(I)V");
    g_art_input_devices = (*env)->GetStaticMethodID(
        env, g_art_bridge, "inputDevices", "()[Ljava/lang/String;");
    g_art_has_vibrator = (*env)->GetStaticMethodID(
        env, g_art_bridge, "hasVibrator", "()Z");
    g_art_vibrate = (*env)->GetStaticMethodID(
        env, g_art_bridge, "vibrate", "(JI)Z");
    g_art_request_permissions = (*env)->GetStaticMethodID(
        env, g_art_bridge, "requestPermissions", "(I[Ljava/lang/String;)V");
    g_art_open_microphone = (*env)->GetStaticMethodID(
        env, g_art_bridge, "openMicrophone", "(II)I");
    g_art_close_microphone = (*env)->GetStaticMethodID(
        env, g_art_bridge, "closeMicrophone", "(I)V");
    g_art_camera_info = (*env)->GetStaticMethodID(
        env, g_art_bridge, "cameraInfo", "()[Ljava/lang/String;");
    g_art_take_photo = (*env)->GetStaticMethodID(
        env, g_art_bridge, "takePhoto", "(ILjava/lang/String;)V");
    if (g_art_supports == NULL || g_art_display_info == NULL ||
        g_art_open_sensors == NULL || g_art_close_sensors == NULL ||
        g_art_input_devices == NULL || g_art_has_vibrator == NULL ||
        g_art_vibrate == NULL || g_art_request_permissions == NULL ||
        g_art_open_microphone == NULL || g_art_close_microphone == NULL ||
        g_art_camera_info == NULL || g_art_take_photo == NULL) {
        clear_exception(env);
        return JNI_VERSION_1_6;
    }
    static JNINativeMethod methods[] = {
        {"nativeRequestPublish", "()Z", (void *)art_request_publish},
        {"nativeRequestRetry", "()Z", (void *)art_request_retry},
        {"nativeInputScene", "()I", (void *)art_scene},
        {"nativeSensorEvent", "(IIJ[F)V", (void *)art_native_sensor_event},
        {"nativePermissionResult", "(IZ)V", (void *)art_native_permission_result},
        {"nativeAudioData", "(IJII[B)V", (void *)art_native_audio_data},
        {"nativePhotoResult", "(IZ[BIIJLjava/lang/String;)V", (void *)art_native_photo_result},
    };
    if ((*env)->RegisterNatives(env, g_art_bridge, methods, (jint)(sizeof(methods) / sizeof(methods[0]))) != 0) {
        clear_exception(env);
        return JNI_VERSION_1_6;
    }
    g_art_vm = vm;
    return JNI_VERSION_1_6;
}

/* GameProtocol v1/v2. Only fixed-width values cross the VM boundary. */
JNIEXPORT jintArray JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeGameExchange(
        JNIEnv *env, jclass clazz, jintArray report) {
    (void)clazz;
    if (!g_art_vm || !g_art_game_exchange || !report) return NULL;
    const jsize size = (*env)->GetArrayLength(env, report);
    if (size != 16 && size != 24) return NULL;
    const jsize command_size = size == 16 ? 4 : 5;
    jint values[24];
    (*env)->GetIntArrayRegion(env, report, 0, size, values);
    if ((*env)->ExceptionCheck(env)) return NULL;

    int attached = 0;
    JNIEnv *art = attach_art(&attached);
    if (!art) return NULL;
    jintArray input = (*art)->NewIntArray(art, size);
    jintArray reply = NULL;
    int ok = 0;
    if (input && !(*art)->ExceptionCheck(art)) {
        (*art)->SetIntArrayRegion(art, input, 0, size, values);
        if (!(*art)->ExceptionCheck(art)) {
            reply = (jintArray)(*art)->CallStaticObjectMethod(
                    art, g_art_bridge, g_art_game_exchange, input);
        }
        if (!(*art)->ExceptionCheck(art) && reply && (*art)->GetArrayLength(art, reply) == command_size) {
            (*art)->GetIntArrayRegion(art, reply, 0, command_size, values);
            ok = !(*art)->ExceptionCheck(art);
        }
    }
    clear_exception(art);
    if (reply) (*art)->DeleteLocalRef(art, reply);
    if (input) (*art)->DeleteLocalRef(art, input);
    detach_art(attached);
    if (!ok) return NULL;
    jintArray out = (*env)->NewIntArray(env, command_size);
    if (out) (*env)->SetIntArrayRegion(env, out, 0, command_size, values);
    return out;
}

JNIEXPORT jboolean JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeAvailable(
    JNIEnv *env,
    jclass clazz,
    jstring capability) {
    (void)clazz;
    if (g_art_vm == NULL || capability == NULL) return JNI_FALSE;
    const char *chars = (*env)->GetStringUTFChars(env, capability, NULL);
    if (chars == NULL) return JNI_FALSE;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    jboolean result = JNI_FALSE;
    if (art_env != NULL) {
        jstring art_capability = (*art_env)->NewStringUTF(art_env, chars);
        if (art_capability != NULL) {
            result = (*art_env)->CallStaticBooleanMethod(
                art_env, g_art_bridge, g_art_supports, art_capability);
            (*art_env)->DeleteLocalRef(art_env, art_capability);
        }
        clear_exception(art_env);
        detach_art(attached);
    }
    (*env)->ReleaseStringUTFChars(env, capability, chars);
    return result;
}

JNIEXPORT jfloatArray JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeDisplayInfo(
    JNIEnv *env,
    jclass clazz) {
    (void)clazz;
    if (g_art_vm == NULL) return NULL;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) return NULL;
    jfloatArray art_array = (jfloatArray)(*art_env)->CallStaticObjectMethod(
        art_env, g_art_bridge, g_art_display_info);
    if ((*art_env)->ExceptionCheck(art_env) || art_array == NULL) {
        clear_exception(art_env);
        if (art_array != NULL) (*art_env)->DeleteLocalRef(art_env, art_array);
        detach_art(attached);
        return NULL;
    }
    jsize length = (*art_env)->GetArrayLength(art_env, art_array);
    jfloat *buffer = length > 0 ? (jfloat *)malloc((size_t)length * sizeof(jfloat)) : NULL;
    if (length > 0 && buffer == NULL) {
        (*art_env)->DeleteLocalRef(art_env, art_array);
        detach_art(attached);
        return NULL;
    }
    if (length > 0) {
        (*art_env)->GetFloatArrayRegion(art_env, art_array, 0, length, buffer);
    }
    (*art_env)->DeleteLocalRef(art_env, art_array);
    detach_art(attached);

    jfloatArray result = (*env)->NewFloatArray(env, length);
    if (result != NULL && length > 0) {
        (*env)->SetFloatArrayRegion(env, result, 0, length, buffer);
    }
    free(buffer);
    return result;
}

JNIEXPORT jboolean JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeHasVibrator(
    JNIEnv *env,
    jclass clazz) {
    (void)env;
    (void)clazz;
    if (g_art_vm == NULL) return JNI_FALSE;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) return JNI_FALSE;
    jboolean result = (*art_env)->CallStaticBooleanMethod(
        art_env, g_art_bridge, g_art_has_vibrator);
    clear_exception(art_env);
    detach_art(attached);
    return result;
}

JNIEXPORT jboolean JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeVibrate(
    JNIEnv *env,
    jclass clazz,
    jlong duration_ms,
    jint amplitude) {
    (void)env;
    (void)clazz;
    if (g_art_vm == NULL) return JNI_FALSE;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) return JNI_FALSE;
    jboolean result = (*art_env)->CallStaticBooleanMethod(
        art_env, g_art_bridge, g_art_vibrate, duration_ms, amplitude);
    clear_exception(art_env);
    detach_art(attached);
    return result;
}

JNIEXPORT jobjectArray JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeInputDevices(
    JNIEnv *env,
    jclass clazz) {
    (void)clazz;
    if (g_art_vm == NULL) return NULL;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) return NULL;
    jobjectArray art_array = (jobjectArray)(*art_env)->CallStaticObjectMethod(
        art_env, g_art_bridge, g_art_input_devices);
    if ((*art_env)->ExceptionCheck(art_env) || art_array == NULL) {
        clear_exception(art_env);
        if (art_array != NULL) (*art_env)->DeleteLocalRef(art_env, art_array);
        detach_art(attached);
        return NULL;
    }
    jsize count = (*art_env)->GetArrayLength(art_env, art_array);
    jclass string_class = (*env)->FindClass(env, "java/lang/String");
    if (string_class == NULL) {
        clear_exception(env);
        (*art_env)->DeleteLocalRef(art_env, art_array);
        detach_art(attached);
        return NULL;
    }
    jobjectArray result = (*env)->NewObjectArray(env, count, string_class, NULL);
    for (jsize i = 0; i < count && result != NULL; i++) {
        jstring art_item = (jstring)(*art_env)->GetObjectArrayElement(art_env, art_array, i);
        if (art_item == NULL) continue;
        const char *chars = (*art_env)->GetStringUTFChars(art_env, art_item, NULL);
        if (chars != NULL) {
            jstring hs_item = (*env)->NewStringUTF(env, chars);
            if (hs_item != NULL) {
                (*env)->SetObjectArrayElement(env, result, i, hs_item);
                (*env)->DeleteLocalRef(env, hs_item);
            }
            (*art_env)->ReleaseStringUTFChars(art_env, art_item, chars);
        }
        (*art_env)->DeleteLocalRef(art_env, art_item);
    }
    (*env)->DeleteLocalRef(env, string_class);
    (*art_env)->DeleteLocalRef(art_env, art_array);
    clear_exception(env);
    detach_art(attached);
    return result;
}

JNIEXPORT jint JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeOpenSensors(
    JNIEnv *env,
    jclass clazz,
    jintArray type_ordinals,
    jobject listener) {
    (void)clazz;
    if (g_art_vm == NULL || listener == NULL) return -1;

    ListenerEntry *entry = (ListenerEntry *)calloc(1, sizeof(ListenerEntry));
    if (entry == NULL) return -1;
    entry->listener = (*env)->NewGlobalRef(env, listener);
    if (entry->listener == NULL || !init_listener_entry(env, entry)) {
        clear_exception(env);
        destroy_listener_entry(env, entry);
        return -1;
    }
    JavaVM *hs_vm = NULL;
    if ((*env)->GetJavaVM(env, &hs_vm) != JNI_OK || hs_vm == NULL) {
        destroy_listener_entry(env, entry);
        return -1;
    }
    entry->vm = hs_vm;

    jsize count = type_ordinals != NULL ? (*env)->GetArrayLength(env, type_ordinals) : 0;
    jint *ordinals = NULL;
    if (count > 0) {
        ordinals = (jint *)malloc((size_t)count * sizeof(jint));
        if (ordinals == NULL) {
            destroy_listener_entry(env, entry);
            return -1;
        }
        (*env)->GetIntArrayRegion(env, type_ordinals, 0, count, ordinals);
    }
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) {
        free(ordinals);
        destroy_listener_entry(env, entry);
        return -1;
    }
    jintArray art_types = (*art_env)->NewIntArray(art_env, count);
    if (art_types != NULL && count > 0) {
        (*art_env)->SetIntArrayRegion(art_env, art_types, 0, count, ordinals);
    }
    free(ordinals);
    jint handle = -1;
    if (art_types != NULL) {
        handle = (*art_env)->CallStaticIntMethod(
            art_env, g_art_bridge, g_art_open_sensors, art_types);
        (*art_env)->DeleteLocalRef(art_env, art_types);
    }
    if ((*art_env)->ExceptionCheck(art_env)) {
        clear_exception(art_env);
        handle = -1;
    }
    detach_art(attached);
    if (handle <= 0) {
        destroy_listener_entry(env, entry);
        return -1;
    }
    entry->handle = handle;
    pthread_mutex_lock(&g_listener_lock);
    entry->next = g_listeners;
    g_listeners = entry;
    pthread_mutex_unlock(&g_listener_lock);
    return handle;
}

JNIEXPORT void JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeRequestPermissions(
    JNIEnv *env,
    jclass clazz,
    jobjectArray permissions,
    jobject callback) {
    (void)clazz;
    if (g_art_vm == NULL || permissions == NULL || callback == NULL) return;
    JavaVM *hs_vm = NULL;
    if ((*env)->GetJavaVM(env, &hs_vm) != JNI_OK || hs_vm == NULL) return;
    PermissionEntry *entry = (PermissionEntry *)calloc(1, sizeof(PermissionEntry));
    if (entry == NULL) return;
    jclass local_callback = (*env)->FindClass(env, "io/opencore/openbridge/PermissionCallback");
    if (local_callback == NULL) {
        clear_exception(env);
        free(entry);
        return;
    }
    entry->callback_class = (jclass)(*env)->NewGlobalRef(env, local_callback);
    entry->on_result = (*env)->GetMethodID(env, local_callback, "onResult", "(Z)V");
    (*env)->DeleteLocalRef(env, local_callback);
    entry->callback = (*env)->NewGlobalRef(env, callback);
    entry->vm = hs_vm;
    if (entry->callback_class == NULL || entry->on_result == NULL || entry->callback == NULL) {
        clear_exception(env);
        if (entry->callback_class != NULL) (*env)->DeleteGlobalRef(env, entry->callback_class);
        if (entry->callback != NULL) (*env)->DeleteGlobalRef(env, entry->callback);
        free(entry);
        return;
    }
    pthread_mutex_lock(&g_permission_lock);
    entry->id = g_next_permission_id++;
    if (g_next_permission_id <= 0) g_next_permission_id = 1;
    entry->next = g_permissions;
    g_permissions = entry;
    int id = entry->id;
    pthread_mutex_unlock(&g_permission_lock);

    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) {
        goto fail;
    }
    jclass string_class = (*art_env)->FindClass(art_env, "java/lang/String");
    jsize count = (*env)->GetArrayLength(env, permissions);
    jobjectArray art_permissions = NULL;
    if (string_class != NULL) {
        art_permissions = (*art_env)->NewObjectArray(art_env, count, string_class, NULL);
        (*art_env)->DeleteLocalRef(art_env, string_class);
    }
    if (art_permissions != NULL) {
        for (jsize i = 0; i < count; i++) {
            jstring hs_item = (jstring)(*env)->GetObjectArrayElement(env, permissions, i);
            if (hs_item == NULL) continue;
            const char *chars = (*env)->GetStringUTFChars(env, hs_item, NULL);
            if (chars != NULL) {
                jstring art_item = (*art_env)->NewStringUTF(art_env, chars);
                if (art_item != NULL) {
                    (*art_env)->SetObjectArrayElement(art_env, art_permissions, i, art_item);
                    (*art_env)->DeleteLocalRef(art_env, art_item);
                }
                (*env)->ReleaseStringUTFChars(env, hs_item, chars);
            }
            (*env)->DeleteLocalRef(env, hs_item);
        }
        (*art_env)->CallStaticVoidMethod(
            art_env, g_art_bridge, g_art_request_permissions, id, art_permissions);
        (*art_env)->DeleteLocalRef(art_env, art_permissions);
    }
    int failed = art_permissions == NULL || (*art_env)->ExceptionCheck(art_env);
    clear_exception(art_env);
    detach_art(attached);
    if (failed) {
        goto fail;
    }
    return;

fail:
    pthread_mutex_lock(&g_permission_lock);
    PermissionEntry **cursor = &g_permissions;
    PermissionEntry *removed = NULL;
    while (*cursor != NULL) {
        if ((*cursor)->id == id) {
            removed = *cursor;
            *cursor = removed->next;
            break;
        }
        cursor = &(*cursor)->next;
    }
    pthread_mutex_unlock(&g_permission_lock);
    if (removed != NULL) {
        (*env)->CallVoidMethod(env, removed->callback, removed->on_result, JNI_FALSE);
        clear_exception(env);
        if (removed->callback_class != NULL) {
            (*env)->DeleteGlobalRef(env, removed->callback_class);
        }
        if (removed->callback != NULL) {
            (*env)->DeleteGlobalRef(env, removed->callback);
        }
        free(removed);
    }
}

JNIEXPORT jint JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeOpenMicrophone(
    JNIEnv *env,
    jclass clazz,
    jint sample_rate,
    jint channels,
    jobject listener) {
    (void)clazz;
    if (g_art_vm == NULL || listener == NULL) return -1;
    JavaVM *hs_vm = NULL;
    if ((*env)->GetJavaVM(env, &hs_vm) != JNI_OK || hs_vm == NULL) return -1;
    AudioEntry *entry = (AudioEntry *)calloc(1, sizeof(AudioEntry));
    if (entry == NULL) return -1;
    entry->vm = hs_vm;
    if (!init_audio_entry(env, entry, listener)) {
        clear_exception(env);
        destroy_audio_entry(env, entry);
        return -1;
    }
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) {
        destroy_audio_entry(env, entry);
        return -1;
    }
    jint handle = (*art_env)->CallStaticIntMethod(
        art_env, g_art_bridge, g_art_open_microphone, sample_rate, channels);
    if ((*art_env)->ExceptionCheck(art_env)) {
        clear_exception(art_env);
        handle = -1;
    }
    detach_art(attached);
    if (handle <= 0) {
        destroy_audio_entry(env, entry);
        return -1;
    }
    entry->handle = handle;
    pthread_mutex_lock(&g_audio_lock);
    entry->next = g_audio_entries;
    g_audio_entries = entry;
    pthread_mutex_unlock(&g_audio_lock);
    return handle;
}

JNIEXPORT void JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeCloseMicrophone(
    JNIEnv *env,
    jclass clazz,
    jint handle) {
    (void)clazz;
    if (handle <= 0) return;
    pthread_mutex_lock(&g_audio_lock);
    AudioEntry **cursor = &g_audio_entries;
    AudioEntry *removed = NULL;
    while (*cursor != NULL) {
        if ((*cursor)->handle == handle) {
            removed = *cursor;
            *cursor = removed->next;
            break;
        }
        cursor = &(*cursor)->next;
    }
    pthread_mutex_unlock(&g_audio_lock);
    if (removed != NULL) {
        destroy_audio_entry(env, removed);
    }
    if (g_art_vm == NULL) return;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env != NULL) {
        (*art_env)->CallStaticVoidMethod(
            art_env, g_art_bridge, g_art_close_microphone, handle);
        clear_exception(art_env);
        detach_art(attached);
    }
}

JNIEXPORT jobjectArray JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeCameraInfo(
    JNIEnv *env,
    jclass clazz) {
    (void)clazz;
    if (g_art_vm == NULL) return NULL;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) return NULL;
    jobjectArray art_array = (jobjectArray)(*art_env)->CallStaticObjectMethod(
        art_env, g_art_bridge, g_art_camera_info);
    if ((*art_env)->ExceptionCheck(art_env) || art_array == NULL) {
        clear_exception(art_env);
        if (art_array != NULL) (*art_env)->DeleteLocalRef(art_env, art_array);
        detach_art(attached);
        return NULL;
    }
    jsize count = (*art_env)->GetArrayLength(art_env, art_array);
    jclass string_class = (*env)->FindClass(env, "java/lang/String");
    if (string_class == NULL) {
        clear_exception(env);
        (*art_env)->DeleteLocalRef(art_env, art_array);
        detach_art(attached);
        return NULL;
    }
    jobjectArray result = (*env)->NewObjectArray(env, count, string_class, NULL);
    for (jsize i = 0; i < count && result != NULL; i++) {
        jstring art_item = (jstring)(*art_env)->GetObjectArrayElement(art_env, art_array, i);
        if (art_item == NULL) continue;
        const char *chars = (*art_env)->GetStringUTFChars(art_env, art_item, NULL);
        if (chars != NULL) {
            jstring hs_item = (*env)->NewStringUTF(env, chars);
            if (hs_item != NULL) {
                (*env)->SetObjectArrayElement(env, result, i, hs_item);
                (*env)->DeleteLocalRef(env, hs_item);
            }
            (*art_env)->ReleaseStringUTFChars(art_env, art_item, chars);
        }
        (*art_env)->DeleteLocalRef(art_env, art_item);
    }
    (*env)->DeleteLocalRef(env, string_class);
    (*art_env)->DeleteLocalRef(art_env, art_array);
    clear_exception(env);
    detach_art(attached);
    return result;
}

JNIEXPORT void JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeTakePhoto(
    JNIEnv *env,
    jclass clazz,
    jstring camera_id,
    jobject callback) {
    (void)clazz;
    if (g_art_vm == NULL || camera_id == NULL || callback == NULL) return;
    JavaVM *hs_vm = NULL;
    if ((*env)->GetJavaVM(env, &hs_vm) != JNI_OK || hs_vm == NULL) return;
    PhotoEntry *entry = (PhotoEntry *)calloc(1, sizeof(PhotoEntry));
    if (entry == NULL) return;
    jclass local_callback = (*env)->FindClass(env, "io/opencore/openbridge/PhotoCallback");
    if (local_callback == NULL) {
        clear_exception(env);
        free(entry);
        return;
    }
    entry->callback_class = (jclass)(*env)->NewGlobalRef(env, local_callback);
    entry->on_photo = (*env)->GetMethodID(env, local_callback, "onPhoto", "([BIIJ)V");
    entry->on_error = (*env)->GetMethodID(
        env, local_callback, "onError", "(Ljava/lang/String;Ljava/lang/String;)V");
    (*env)->DeleteLocalRef(env, local_callback);
    entry->callback = (*env)->NewGlobalRef(env, callback);
    entry->vm = hs_vm;
    if (entry->callback_class == NULL || entry->on_photo == NULL ||
        entry->on_error == NULL || entry->callback == NULL) {
        clear_exception(env);
        if (entry->callback_class != NULL) (*env)->DeleteGlobalRef(env, entry->callback_class);
        if (entry->callback != NULL) (*env)->DeleteGlobalRef(env, entry->callback);
        free(entry);
        return;
    }
    pthread_mutex_lock(&g_photo_lock);
    entry->id = g_next_photo_id++;
    if (g_next_photo_id <= 0) g_next_photo_id = 1;
    entry->next = g_photos;
    g_photos = entry;
    int id = entry->id;
    pthread_mutex_unlock(&g_photo_lock);

    const char *chars = (*env)->GetStringUTFChars(env, camera_id, NULL);
    if (chars == NULL) {
        remove_and_fail_photo(env, id, "NOT_AVAILABLE", "invalid camera id");
        return;
    }
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env == NULL) {
        (*env)->ReleaseStringUTFChars(env, camera_id, chars);
        remove_and_fail_photo(env, id, "NOT_AVAILABLE", "ART bridge unavailable");
        return;
    }
    jstring art_camera_id = (*art_env)->NewStringUTF(art_env, chars);
    (*env)->ReleaseStringUTFChars(env, camera_id, chars);
    int failed = art_camera_id == NULL;
    if (!failed) {
        (*art_env)->CallStaticVoidMethod(
            art_env, g_art_bridge, g_art_take_photo, id, art_camera_id);
        (*art_env)->DeleteLocalRef(art_env, art_camera_id);
        failed = (*art_env)->ExceptionCheck(art_env) != 0;
    }
    clear_exception(art_env);
    detach_art(attached);
    if (failed) {
        remove_and_fail_photo(env, id, "NOT_AVAILABLE", "camera capture could not start");
    }
}

JNIEXPORT void JNICALL
Java_io_opencore_openbridge_NativeMethods_nativeCloseSensors(
    JNIEnv *env,
    jclass clazz,
    jint handle) {
    (void)clazz;
    if (handle <= 0) return;
    pthread_mutex_lock(&g_listener_lock);
    ListenerEntry **cursor = &g_listeners;
    ListenerEntry *removed = NULL;
    while (*cursor != NULL) {
        if ((*cursor)->handle == handle) {
            removed = *cursor;
            *cursor = removed->next;
            break;
        }
        cursor = &(*cursor)->next;
    }
    pthread_mutex_unlock(&g_listener_lock);
    if (removed != NULL) {
        destroy_listener_entry(env, removed);
    }
    if (g_art_vm == NULL) return;
    int attached = 0;
    JNIEnv *art_env = attach_art(&attached);
    if (art_env != NULL) {
        (*art_env)->CallStaticVoidMethod(art_env, g_art_bridge, g_art_close_sensors, handle);
        clear_exception(art_env);
        detach_art(attached);
    }
}
