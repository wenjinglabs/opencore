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
#include <string.h>

#define TAG "openbridge-native"

static JavaVM *g_art_vm = NULL;
static jclass g_art_bridge = NULL;
static jmethodID g_art_supports = NULL;
static jmethodID g_art_display_info = NULL;
static jmethodID g_art_open_sensors = NULL;
static jmethodID g_art_close_sensors = NULL;
static jmethodID g_art_input_devices = NULL;
static jmethodID g_art_has_vibrator = NULL;
static jmethodID g_art_vibrate = NULL;

static pthread_mutex_t g_listener_lock = PTHREAD_MUTEX_INITIALIZER;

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
    if (g_art_supports == NULL || g_art_display_info == NULL ||
        g_art_open_sensors == NULL || g_art_close_sensors == NULL ||
        g_art_input_devices == NULL || g_art_has_vibrator == NULL ||
        g_art_vibrate == NULL) {
        clear_exception(env);
        return JNI_VERSION_1_6;
    }
    static JNINativeMethod methods[] = {
        {"nativeSensorEvent", "(IIJ[F)V", (void *)art_native_sensor_event},
    };
    if ((*env)->RegisterNatives(env, g_art_bridge, methods, 1) != 0) {
        clear_exception(env);
        return JNI_VERSION_1_6;
    }
    g_art_vm = vm;
    return JNI_VERSION_1_6;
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
