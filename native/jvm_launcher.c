/*
 * opencore clean-room JVM launcher bridge (Apache-2.0).
 *
 * Uses the public JNI Invocation API (dlopen libjvm.so -> JNI_CreateJavaVM) on
 * a dedicated pthread to start an external JRE strictly in-process without
 * calling execv() (avoiding Android 10+ SELinux execute_no_trans denials).
 * Redirects stdout/stderr to LaunchHandle.logs via the cached Kotlin callback.
 */
#include "opencore_bridge.h"
#include <android/log.h>
#include <dlfcn.h>
#include <limits.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/system_properties.h>
#include <unistd.h>

#define TAG "opencore-jvm"
#define MC_TAG "opencore-mc"

#ifndef JNI_VERSION_1_8
#define JNI_VERSION_1_8 0x00010008
#endif

typedef jint(JNICALL *CreateJavaVmFn)(JavaVM **pvm, void **penv, void *args);

typedef struct {
    CreateJavaVmFn create_vm;
    JavaVMOption *options;
    jint option_count;
    char *main_class;
    char **game_args;
    int game_arg_count;
    int exit_code;
} JvmThreadArgs;

/* Embedded HotSpot VM for the active game session. The Android ART VM is
 * cached separately in jni_bridge.c; never confuse the two. */
/* All ownership and exit state below is protected by g_game_vm_lock. */
static JavaVM *g_game_vm = NULL;
static int g_exit_requested = 0;
static int g_game_launch_active = 0;
static uintptr_t g_game_generation = 0;
enum ExitPhase { EXIT_NONE, EXIT_SCHEDULED, EXIT_ATTACHING, EXIT_ATTACHED, EXIT_DIRECT };
static enum ExitPhase g_exit_phase = EXIT_NONE;
static pthread_mutex_t g_game_vm_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t g_exit_cond = PTHREAD_COND_INITIALIZER;

/* HotSpot calls the JNI exit hook after System.exit shutdown hooks. In the
 * dedicated game process, libc exit() would run global C++ destructors
 * while Android's HWUI workers can still be using their mutexes. */
static void JNICALL game_vm_exit(jint code) {
    __android_log_print(ANDROID_LOG_INFO, TAG, "Game VM exit status=%d", (int)code);
    _exit(code);
}

/* Graceful requests use status 0 (the only existing caller). Preserve
 * System.exit and the process-exit fallback on the attached game thread. */
static void exit_on_game_thread(JNIEnv *env) {
    if (env != NULL) {
        jclass sys_cls = (*env)->FindClass(env, "java/lang/System");
        if (sys_cls != NULL) {
            jmethodID exit_mid = (*env)->GetStaticMethodID(env, sys_cls, "exit", "(I)V");
            if (exit_mid != NULL) (*env)->CallStaticVoidMethod(env, sys_cls, exit_mid, 0);
        }
    }
    _exit(0);
}

static void *exit_jvm_thread(void *arg) {
    uintptr_t generation = (uintptr_t)arg;
    pthread_mutex_lock(&g_game_vm_lock);
    if (!g_game_launch_active || generation != g_game_generation ||
        g_game_vm == NULL || g_exit_phase != EXIT_SCHEDULED) {
        pthread_mutex_unlock(&g_game_vm_lock);
        return NULL;
    }
    JavaVM *vm = g_game_vm;
    g_exit_phase = EXIT_ATTACHING;
    pthread_mutex_unlock(&g_game_vm_lock);

    JNIEnv *env = NULL;
    jint rc = (*vm)->AttachCurrentThread(vm, &env, NULL);
    pthread_mutex_lock(&g_game_vm_lock);
    /* The owning VM thread cannot retire while Attach is in flight. Keep
     * failure's process exit inside that live lease, before releasing it. */
    if (rc != JNI_OK || env == NULL) _exit(0);
    g_exit_phase = EXIT_ATTACHED;
    pthread_cond_broadcast(&g_exit_cond);
    pthread_mutex_unlock(&g_game_vm_lock);
    /* AttachCurrentThread is non-daemon. DestroyJavaVM must now wait for
     * this attached thread; never detach before the terminal exit path. */
    exit_on_game_thread(env);
    return NULL;
}

static void request_game_jvm_exit(void) {
    pthread_mutex_lock(&g_game_vm_lock);
    g_exit_requested = 1;
    /* Before VM publication the pending request is processed by its owner.
     * Coalesce duplicate graceful requests; force remains independent. */
    if (g_game_launch_active && g_game_vm != NULL && g_exit_phase == EXIT_NONE) {
        pthread_t thread;
        g_exit_phase = EXIT_SCHEDULED;
        if (pthread_create(&thread, NULL, exit_jvm_thread,
                           (void *)g_game_generation) != 0) {
            /* The exact current VM is still published under this lock. */
            _exit(0);
        }
        pthread_detach(thread);
    }
    pthread_mutex_unlock(&g_game_vm_lock);
}

/* Called by the original owning JVM thread immediately before DestroyJavaVM.
 * A scheduled worker becomes stale; wait only for the in-flight attachment
 * handoff. A successful non-daemon attach transfers lifetime responsibility
 * to the JVM's standard DestroyJavaVM contract. Never hold the lock in JNI. */
static void retire_game_vm(JavaVM *vm) {
    pthread_mutex_lock(&g_game_vm_lock);
    while (g_game_vm == vm && g_exit_phase == EXIT_ATTACHING) {
        pthread_cond_wait(&g_exit_cond, &g_game_vm_lock);
    }
    if (g_game_vm == vm) {
        g_game_vm = NULL;
        g_exit_phase = EXIT_NONE;
    }
    pthread_mutex_unlock(&g_game_vm_lock);
}

static char *dup_jstring(JNIEnv *env, jstring value) {
    if (value == NULL) {
        return NULL;
    }
    const char *utf = (*env)->GetStringUTFChars(env, value, NULL);
    if (utf == NULL) {
        return NULL;
    }
    char *copy = strdup(utf);
    (*env)->ReleaseStringUTFChars(env, value, utf);
    return copy;
}

static void derive_jre_home(const char *java_binary, char *out, size_t out_size) {
    const char *last = strrchr(java_binary, '/');
    if (last == NULL) {
        snprintf(out, out_size, ".");
        return;
    }
    const char *prev = last;
    while (prev > java_binary && *(prev - 1) != '/') {
        prev--;
    }
    size_t len = (size_t)(last - java_binary);
    if ((size_t)(last - prev) == 3 && strncmp(prev, "bin", 3) == 0) {
        len = prev > java_binary ? (size_t)(prev - 1 - java_binary) : 0;
    }
    snprintf(out, out_size, "%.*s", (int)len, java_binary);
}

static void emit_both(const char *line) {
    __android_log_print(ANDROID_LOG_INFO, MC_TAG, "%s", line);
    opencore_emit_log(line);
}

static void *log_reader_thread(void *arg) {
    int fd = (int)(intptr_t)arg;
    char buffer[2048];
    size_t used = 0;
    for (;;) {
        char chunk[512];
        ssize_t n = read(fd, chunk, sizeof(chunk));
        if (n <= 0) {
            break;
        }
        for (ssize_t i = 0; i < n; i++) {
            if (chunk[i] == '\n') {
                buffer[used] = '\0';
                emit_both(buffer);
                used = 0;
            } else if (used + 1 < sizeof(buffer)) {
                buffer[used++] = chunk[i];
            }
        }
    }
    if (used > 0) {
        buffer[used] = '\0';
        emit_both(buffer);
    }
    close(fd);
    return NULL;
}

static void *open_first(const char *const *paths, int count) {
    for (int i = 0; i < count; i++) {
        void *handle = dlopen(paths[i], RTLD_NOW | RTLD_GLOBAL);
        if (handle != NULL) {
            return handle;
        }
    }
    return NULL;
}

static void *preload_optional(const char *jre_home, const char *rel_path) {
    char full[1200];
    snprintf(full, sizeof(full), "%s/%s", jre_home, rel_path);
    return dlopen(full, RTLD_LAZY | RTLD_GLOBAL);
}

static void preload_from_ld_path(const char *ld_path, const char *soname) {
    if (ld_path == NULL || ld_path[0] == '\0' || soname == NULL || soname[0] == '\0') {
        return;
    }
    const char *cursor = ld_path;
    while (*cursor != '\0') {
        const char *sep = strchr(cursor, ':');
        size_t dir_len = sep != NULL ? (size_t)(sep - cursor) : strlen(cursor);
        if (dir_len > 0 && dir_len + strlen(soname) + 2 < 1200) {
            char full[1200];
            snprintf(full, sizeof(full), "%.*s/%s", (int)dir_len, cursor, soname);
            if (access(full, R_OK) == 0 && dlopen(full, RTLD_LAZY | RTLD_GLOBAL) != NULL) {
                return;
            }
        }
        if (sep == NULL) {
            break;
        }
        cursor = sep + 1;
    }
}

static void preload_jre_and_runtime_libraries(const char *jre_home) {
    /*
     * Android bionic linker namespaces do not re-scan LD_LIBRARY_PATH set via
     * setenv() after process launch. Preload JRE and Android runtime shared
     * libraries in dependency order with RTLD_GLOBAL so later dlopen() calls
     * (e.g. libnio.so -> libnet.so, libgl4es -> libc++_shared.so) resolve.
     */
    static const char *const jre_libs[] = {
        "lib/libjli.so",
        "lib/libverify.so",
        "lib/libjava.so",
        "lib/libjimage.so",
        "lib/libzip.so",
        "lib/libnet.so",
        "lib/libnio.so",
        "lib/libmanagement.so",
        "lib/libmanagement_ext.so",
        "lib/libawt.so",
        "lib/libawt_headless.so",
        "lib/libfreetype.so",
        "lib/libfontmanager.so",
        "lib/liblcms.so",
        "lib/libjavajpeg.so",
        "lib/libmlib_image.so",
        "lib/libextnet.so",
        "lib/libprefs.so",
        "lib/libinstrument.so",
        "lib/libjaas.so",
        "lib/libj2gss.so",
        "lib/libj2pkcs11.so",
        "lib/libjawt.so",
        "lib/librmi.so",
    };
    for (size_t i = 0; i < sizeof(jre_libs) / sizeof(jre_libs[0]); i++) {
        preload_optional(jre_home, jre_libs[i]);
    }
    const char *ld_path = getenv("LD_LIBRARY_PATH");
    preload_from_ld_path(ld_path, "libc++_shared.so");
    preload_from_ld_path(ld_path, "libopenal.so");
    /* Prefer Java Sound from the same JRE. Older split packs need a fallback. */
    if (preload_optional(jre_home, "lib/libjsound.so") == NULL) {
        preload_from_ld_path(ld_path, "libjsound.so");
    }
    preload_from_ld_path(ld_path, "libjnidispatch.so");
    /* Do NOT preload renderer .so (e.g. libgl4es_114.so) before an EGLContext
     * exists; LWJGL loads it on the render thread after eglMakeCurrent. */
}

enum NativeBridge { BRIDGE_NONE, BRIDGE_HOUDINI, BRIDGE_OTHER };

static enum NativeBridge native_bridge(void) {
#if defined(__aarch64__)
    char bridge[PROP_VALUE_MAX] = {0};
    if (__system_property_get("ro.dalvik.vm.native.bridge", bridge) > 0 &&
        bridge[0] != '\0' && strcmp(bridge, "0") != 0) {
        return strstr(bridge, "houdini") ? BRIDGE_HOUDINI : BRIDGE_OTHER;
    }
#endif
    /* A native x86_64 build may run on a host advertising an ARM bridge. */
    return BRIDGE_NONE;
}

static const char process_mode[] = "-Djdk.lang.Process.launchMechanism";
static const char houdini_process_option[] = "-Djdk.lang.Process.launchMechanism=FORK";

static void describe_java_exception(JNIEnv *jvm_env) {
    jthrowable ex = (*jvm_env)->ExceptionOccurred(jvm_env);
    if (ex == NULL) {
        return;
    }
    (*jvm_env)->ExceptionClear(jvm_env);
    jclass throwable_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/Throwable");
    if (throwable_cls != NULL) {
        jmethodID print_stack = (*jvm_env)->GetMethodID(jvm_env, throwable_cls, "printStackTrace", "()V");
        if (print_stack != NULL) {
            (*jvm_env)->CallVoidMethod(jvm_env, ex, print_stack);
            (*jvm_env)->ExceptionClear(jvm_env);
        }
        (*jvm_env)->DeleteLocalRef(jvm_env, throwable_cls);
    }
    (*jvm_env)->DeleteLocalRef(jvm_env, ex);
}

/* Best effort for the target game VM only. Stop at the first failed
 * lookup or pending exception; cleanup/clear preserves the optional
 * class-loader binding policy, never using an invalid JNI result. */
static void bind_system_class_loader(JNIEnv *jvm_env) {
    jclass cl_cls = NULL, thread_cls = NULL;
    jobject sys_cl = NULL, thread = NULL;
    cl_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/ClassLoader");
    if ((*jvm_env)->ExceptionCheck(jvm_env) || cl_cls == NULL) goto done;
    thread_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/Thread");
    if ((*jvm_env)->ExceptionCheck(jvm_env) || thread_cls == NULL) goto done;

    jmethodID get_sys = (*jvm_env)->GetStaticMethodID(
        jvm_env, cl_cls, "getSystemClassLoader", "()Ljava/lang/ClassLoader;");
    if ((*jvm_env)->ExceptionCheck(jvm_env) || get_sys == NULL) goto done;
    jmethodID cur_thread = (*jvm_env)->GetStaticMethodID(
        jvm_env, thread_cls, "currentThread", "()Ljava/lang/Thread;");
    if ((*jvm_env)->ExceptionCheck(jvm_env) || cur_thread == NULL) goto done;
    jmethodID set_ccl = (*jvm_env)->GetMethodID(
        jvm_env, thread_cls, "setContextClassLoader", "(Ljava/lang/ClassLoader;)V");
    if ((*jvm_env)->ExceptionCheck(jvm_env) || set_ccl == NULL) goto done;

    sys_cl = (*jvm_env)->CallStaticObjectMethod(jvm_env, cl_cls, get_sys);
    if ((*jvm_env)->ExceptionCheck(jvm_env)) goto done;
    thread = (*jvm_env)->CallStaticObjectMethod(jvm_env, thread_cls, cur_thread);
    if ((*jvm_env)->ExceptionCheck(jvm_env)) goto done;
    if (sys_cl != NULL && thread != NULL) {
        (*jvm_env)->CallVoidMethod(jvm_env, thread, set_ccl, sys_cl);
    }

done:
    if ((*jvm_env)->ExceptionCheck(jvm_env)) (*jvm_env)->ExceptionClear(jvm_env);
    if (sys_cl != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, sys_cl);
    if (thread != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, thread);
    if (cl_cls != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, cl_cls);
    if (thread_cls != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, thread_cls);
}

/* Cache the host's AWT mode before client mods have a chance to change
 * java.awt.headless while configuring desktop look and feel. Otherwise
 * AWT may try to load X11 and leave ImageIO unusable for saved world icons.
 * Minimal JREs may omit java.desktop altogether. */
static void initialize_awt_mode(JNIEnv *env) {
    jclass graphics = (*env)->FindClass(env, "java/awt/GraphicsEnvironment");
    if (!(*env)->ExceptionCheck(env) && graphics != NULL) {
        jmethodID is_headless = (*env)->GetStaticMethodID(env, graphics, "isHeadless", "()Z");
        if (!(*env)->ExceptionCheck(env) && is_headless != NULL) {
            jboolean headless = (*env)->CallStaticBooleanMethod(env, graphics, is_headless);
            if (!(*env)->ExceptionCheck(env)) {
                __android_log_print(ANDROID_LOG_INFO, TAG, "AWT headless=%d", headless);
            }
        }
    }
    if (graphics != NULL) (*env)->DeleteLocalRef(env, graphics);
    if ((*env)->ExceptionCheck(env)) (*env)->ExceptionClear(env);
}

/* Preserve the existing direct lookup first, then the dotted JPMS
 * fallback. The latter's pending exception is left for the game's
 * existing fatal-startup diagnostic; do not clear it and call onward. */
static jclass find_game_main_class(JNIEnv *env, const char *slash_class, const char *dotted_class) {
    jclass main_cls = (*env)->FindClass(env, slash_class);
    if (!(*env)->ExceptionCheck(env) && main_cls != NULL) return main_cls;
    if (main_cls != NULL) (*env)->DeleteLocalRef(env, main_cls);
    main_cls = NULL;
    (*env)->ExceptionClear(env);

    jclass cl_cls = NULL;
    jobject sys_cl = NULL;
    jstring dotted = NULL;
    cl_cls = (*env)->FindClass(env, "java/lang/ClassLoader");
    if ((*env)->ExceptionCheck(env) || cl_cls == NULL) goto done;
    jmethodID get_sys = (*env)->GetStaticMethodID(
        env, cl_cls, "getSystemClassLoader", "()Ljava/lang/ClassLoader;");
    if ((*env)->ExceptionCheck(env) || get_sys == NULL) goto done;
    jmethodID load_cls = (*env)->GetMethodID(
        env, cl_cls, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;");
    if ((*env)->ExceptionCheck(env) || load_cls == NULL) goto done;
    sys_cl = (*env)->CallStaticObjectMethod(env, cl_cls, get_sys);
    if ((*env)->ExceptionCheck(env) || sys_cl == NULL) goto done;
    dotted = (*env)->NewStringUTF(env, dotted_class);
    if ((*env)->ExceptionCheck(env) || dotted == NULL) goto done;
    main_cls = (jclass)(*env)->CallObjectMethod(env, sys_cl, load_cls, dotted);
    if ((*env)->ExceptionCheck(env)) {
        if (main_cls != NULL) (*env)->DeleteLocalRef(env, main_cls);
        main_cls = NULL;
    }

done:
    if (dotted != NULL) (*env)->DeleteLocalRef(env, dotted);
    if (sys_cl != NULL) (*env)->DeleteLocalRef(env, sys_cl);
    if (cl_cls != NULL) (*env)->DeleteLocalRef(env, cl_cls);
    return main_cls;
}

static void *jvm_main_thread(void *arg) {
    JvmThreadArgs *ctx = (JvmThreadArgs *)arg;
    JavaVM *jvm = NULL;
    JNIEnv *jvm_env = NULL;

    JavaVMInitArgs vm_args;
    memset(&vm_args, 0, sizeof(vm_args));
    vm_args.version = JNI_VERSION_1_8;
    vm_args.nOptions = ctx->option_count;
    vm_args.options = ctx->options;
    vm_args.ignoreUnrecognized = JNI_TRUE;

    /* Prepare this native allocation before starting HotSpot. A failure
     * must not return while a newly created VM remains running. */
    char *slash_class = strdup(ctx->main_class);
    if (slash_class == NULL) {
        ctx->exit_code = -3;
        return NULL;
    }
    for (char *p = slash_class; *p != '\0'; p++) {
        if (*p == '.') {
            *p = '/';
        }
    }

    jint rc = ctx->create_vm(&jvm, (void **)&jvm_env, &vm_args);
    if (rc != JNI_OK || jvm == NULL || jvm_env == NULL) {
        char msg[256];
        snprintf(msg, sizeof(msg), "JNI_CreateJavaVM failed: %d", (int)rc);
        free(slash_class);
        emit_both(msg);
        ctx->exit_code = -2;
        return NULL;
    }

    emit_both("HotSpot JVM created via JNI_CreateJavaVM");
    pthread_mutex_lock(&g_game_vm_lock);
    g_game_vm = jvm;
    int exit_after_start = g_exit_requested;
    if (exit_after_start) g_exit_phase = EXIT_DIRECT;
    pthread_mutex_unlock(&g_game_vm_lock);
    if (exit_after_start) {
        JNIEnv *exit_env = NULL;
        if ((*jvm)->AttachCurrentThread(jvm, &exit_env, NULL) != JNI_OK) exit_env = NULL;
        exit_on_game_thread(exit_env);
    }
    bind_system_class_loader(jvm_env);
    initialize_awt_mode(jvm_env);

    jclass main_cls = find_game_main_class(jvm_env, slash_class, ctx->main_class);
    if (main_cls == NULL) {
        char msg[512];
        snprintf(msg, sizeof(msg), "FindClass/loadClass failed: %s", ctx->main_class);
        emit_both(msg);
        describe_java_exception(jvm_env);
        free(slash_class);
        retire_game_vm(jvm);
        (*jvm)->DestroyJavaVM(jvm);
        ctx->exit_code = 1;
        return NULL;
    }
    free(slash_class);

    jmethodID main_mid = (*jvm_env)->GetStaticMethodID(
        jvm_env, main_cls, "main", "([Ljava/lang/String;)V");
    if ((*jvm_env)->ExceptionCheck(jvm_env) || main_mid == NULL) {
        emit_both("GetStaticMethodID main([Ljava/lang/String;)V failed");
        describe_java_exception(jvm_env);
        retire_game_vm(jvm);
        (*jvm)->DestroyJavaVM(jvm);
        ctx->exit_code = 1;
        return NULL;
    }

    jclass str_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/String");
    jobjectArray jargs = (*jvm_env)->NewObjectArray(jvm_env, ctx->game_arg_count, str_cls, NULL);
    for (int i = 0; i < ctx->game_arg_count; i++) {
        jstring item = (*jvm_env)->NewStringUTF(jvm_env, ctx->game_args[i]);
        (*jvm_env)->SetObjectArrayElement(jvm_env, jargs, i, item);
        (*jvm_env)->DeleteLocalRef(jvm_env, item);
    }

    (*jvm_env)->CallStaticVoidMethod(jvm_env, main_cls, main_mid, jargs);
    if ((*jvm_env)->ExceptionCheck(jvm_env)) {
        describe_java_exception(jvm_env);
        ctx->exit_code = 1;
    } else {
        ctx->exit_code = 0;
    }

    fflush(stdout);
    fflush(stderr);
    retire_game_vm(jvm);
    (*jvm)->DestroyJavaVM(jvm);
    return NULL;
}

static void free_string_list(char **items, int count) {
    if (items == NULL) return;
    for (int i = 0; i < count; i++) {
        free(items[i]);
    }
    free(items);
}

static const char *map_two_arg_jvm_flag(const char *flag) {
    if (strcmp(flag, "-cp") == 0 || strcmp(flag, "-classpath") == 0) return "-Djava.class.path=";
    if (strcmp(flag, "-p") == 0 || strcmp(flag, "--module-path") == 0) return "--module-path=";
    if (strcmp(flag, "--add-modules") == 0) return "--add-modules=";
    if (strcmp(flag, "--add-opens") == 0) return "--add-opens=";
    if (strcmp(flag, "--add-exports") == 0) return "--add-exports=";
    if (strcmp(flag, "--add-reads") == 0) return "--add-reads=";
    if (strcmp(flag, "--patch-module") == 0) return "--patch-module=";
    if (strcmp(flag, "--limit-modules") == 0) return "--limit-modules=";
    if (strcmp(flag, "--upgrade-module-path") == 0) return "--upgrade-module-path=";
    return NULL;
}

/* Only the outer game-launch setup uses these checked helpers. Leave
 * processor JNI paths and their existing ownership contracts separate. A
 * pending ART exception is not cleared or reported through a Java callback;
 * ordinary native allocation failure returns the launch setup code -1. */
static int launch_copy_string(JNIEnv *env, jstring value, char **out) {
    *out = NULL;
    if ((*env)->ExceptionCheck(env)) return 0;
    if (value == NULL) return 1;
    const char *utf = (*env)->GetStringUTFChars(env, value, NULL);
    if (utf == NULL) return 0;
    char *copy = NULL;
    if (!(*env)->ExceptionCheck(env)) copy = strdup(utf);
    /* Release and local-reference deletion are permitted with a pending
     * exception. Do not invoke any other Java methods in this failure path. */
    (*env)->ReleaseStringUTFChars(env, value, utf);
    if (copy == NULL || (*env)->ExceptionCheck(env)) {
        free(copy);
        return 0;
    }
    *out = copy;
    return 1;
}

static int launch_array_count(JNIEnv *env, jobjectArray array, jsize *count) {
    *count = 0;
    if ((*env)->ExceptionCheck(env)) return 0;
    if (array == NULL) return 1;
    *count = (*env)->GetArrayLength(env, array);
    return *count >= 0 && !(*env)->ExceptionCheck(env);
}

static int launch_copy_element(JNIEnv *env, jobjectArray array, jsize index, char **out) {
    *out = NULL;
    if ((*env)->ExceptionCheck(env)) return 0;
    jstring item = (jstring)(*env)->GetObjectArrayElement(env, array, index);
    int ok = 0;
    if (!(*env)->ExceptionCheck(env)) ok = launch_copy_string(env, item, out);
    if (item != NULL) (*env)->DeleteLocalRef(env, item);
    if (!ok || (*env)->ExceptionCheck(env)) {
        free(*out);
        *out = NULL;
        return 0;
    }
    return 1;
}

static char **launch_string_list(jsize count) {
    if (count < 0 || (size_t)count > SIZE_MAX / sizeof(char *) - 1) return NULL;
    return (char **)calloc((size_t)count + 1, sizeof(char *));
}

static char *launch_concat_option(const char *prefix, const char *value) {
    size_t a = strlen(prefix), b = strlen(value);
    if (a == SIZE_MAX || b > SIZE_MAX - a - 1) return NULL;
    char *text = (char *)malloc(a + b + 1);
    if (text != NULL) {
        memcpy(text, prefix, a);
        memcpy(text + a, value, b + 1);
    }
    return text;
}

/* Takes ownership of text even on a capacity failure. All successfully
 * appended strings remain owned until the JVM thread completes. */
static int launch_append_option(JavaVMOption *options, char **owners,
                                size_t capacity, int *count, char *text) {
    if (text == NULL) return 0;
    if (*count < 0 || (size_t)*count >= capacity || *count == INT_MAX) {
        free(text);
        return 0;
    }
    owners[*count] = text;
    options[*count].optionString = text;
    ++*count;
    return 1;
}

static jint launch_game_jvm(
    JNIEnv *env,
    jobject thiz,
    jstring java_binary,
    jobjectArray jvm_args,
    jstring main_class,
    jobjectArray game_args,
    jobjectArray env_pairs,
    jstring working_dir) {
    (void)thiz;
    char *binary = NULL, *main_cls_str = NULL, *workdir = NULL;
    char **raw_jvm = NULL, **owned_opts = NULL, **game_list = NULL;
    JavaVMOption *options = NULL;
    jsize raw_jvm_count = 0, game_count = 0, env_count = 0;
    int opt_count = 0, changed_cwd = 0;
    char original_cwd[PATH_MAX];
    jint result = -1;
    if (!launch_copy_string(env, java_binary, &binary) || binary == NULL ||
        !launch_copy_string(env, main_class, &main_cls_str) || main_cls_str == NULL ||
        !launch_copy_string(env, working_dir, &workdir) ||
        !launch_array_count(env, env_pairs, &env_count)) goto cleanup;

    for (jsize i = 0; i < env_count; i++) {
        char *entry = NULL;
        if (!launch_copy_element(env, env_pairs, i, &entry)) goto cleanup;
        if (entry != NULL) {
            char *eq = strchr(entry, '=');
            if (eq != NULL) {
                *eq = '\0';
                setenv(entry, eq + 1, 1);
            }
            free(entry);
        }
    }

    if (workdir != NULL && workdir[0] != '\0' && getcwd(original_cwd, sizeof(original_cwd)) != NULL) {
        if (chdir(workdir) == 0) {
            changed_cwd = 1;
        }
    }

    char jre_home[1024];
    derive_jre_home(binary, jre_home, sizeof(jre_home));
    char libjvm_server[1200];
    char libjvm_lib[1200];
    snprintf(libjvm_server, sizeof(libjvm_server), "%s/lib/server/libjvm.so", jre_home);
    snprintf(libjvm_lib, sizeof(libjvm_lib), "%s/lib/libjvm.so", jre_home);

    // JRE 25 libjvm.so links libc++_shared.so (provided by renderer/libjsound packs).
    // Preload it before dlopen: Bionic does not re-scan LD_LIBRARY_PATH set after process start.
    preload_from_ld_path(getenv("LD_LIBRARY_PATH"), "libc++_shared.so");

    const char *jvm_candidates[] = {libjvm_server, libjvm_lib};
    void *jvm_handle = open_first(jvm_candidates, 2);
    if (jvm_handle == NULL) {
        const char *err = dlerror();
        char msg[512];
        snprintf(msg, sizeof(msg), "dlopen libjvm failed from %s: %s", jre_home, err ? err : "unknown");
        if (!(*env)->ExceptionCheck(env)) emit_both(msg);
        goto cleanup;
    }
    preload_jre_and_runtime_libraries(jre_home);

    CreateJavaVmFn create_vm = (CreateJavaVmFn)dlsym(jvm_handle, "JNI_CreateJavaVM");
    if (create_vm == NULL) {
        const char *err = dlerror();
        char msg[512];
        snprintf(msg, sizeof(msg), "dlsym JNI_CreateJavaVM failed: %s", err ? err : "unknown");
        if (!(*env)->ExceptionCheck(env)) emit_both(msg);
        goto cleanup;
    }

    if (!launch_array_count(env, jvm_args, &raw_jvm_count) ||
        raw_jvm_count > INT_MAX - 11) goto cleanup;
    raw_jvm = launch_string_list(raw_jvm_count);
    if (raw_jvm == NULL) goto cleanup;
    for (jsize i = 0; i < raw_jvm_count; i++) {
        if (!launch_copy_element(env, jvm_args, i, &raw_jvm[i])) goto cleanup;
    }

    const size_t capacity = (size_t)raw_jvm_count + 11;
    if (capacity > SIZE_MAX / sizeof(JavaVMOption) ||
        capacity > SIZE_MAX / sizeof(char *)) goto cleanup;
    options = (JavaVMOption *)calloc(capacity, sizeof(JavaVMOption));
    if (options == NULL) goto cleanup;
    owned_opts = (char **)calloc(capacity, sizeof(char *));
    if (owned_opts == NULL) goto cleanup;
    int has_java_home = 0;
    int has_block_zeroing = 0;
    int has_unlock_diag = 0;
    int has_implicit_null = 0;
    int has_xint = 0;
    int has_process_mode = 0;
    int has_win_width = 0;
    int has_win_height = 0;
    for (jsize i = 0; i < raw_jvm_count; i++) {
        if (raw_jvm[i] == NULL || raw_jvm[i][0] == '\0') continue;
        const char *mapped_prefix = map_two_arg_jvm_flag(raw_jvm[i]);
        if (mapped_prefix != NULL && i + 1 < raw_jvm_count && raw_jvm[i + 1] != NULL) {
            char *combined = launch_concat_option(mapped_prefix, raw_jvm[i + 1]);
            if (!launch_append_option(options, owned_opts, capacity, &opt_count, combined)) goto cleanup;
            i++;
            continue;
        }
        if (strncmp(raw_jvm[i], "-Djava.home=", 12) == 0) has_java_home = 1;
        if (strstr(raw_jvm[i], "UseBlockZeroing") != NULL) has_block_zeroing = 1;
        if (strstr(raw_jvm[i], "UnlockDiagnosticVMOptions") != NULL) has_unlock_diag = 1;
        if (strstr(raw_jvm[i], "ImplicitNullChecks") != NULL) has_implicit_null = 1;
        if (strcmp(raw_jvm[i], "-Xint") == 0) has_xint = 1;
        if (strncmp(raw_jvm[i], process_mode, sizeof(process_mode) - 1) == 0 &&
            (raw_jvm[i][sizeof(process_mode) - 1] == '=' || raw_jvm[i][sizeof(process_mode) - 1] == '\0')) {
            has_process_mode = 1;
        }
        if (strncmp(raw_jvm[i], "-Dglfwstub.windowWidth=", 23) == 0) has_win_width = 1;
        if (strncmp(raw_jvm[i], "-Dglfwstub.windowHeight=", 24) == 0) has_win_height = 1;
        /* Transfer the JNI-converted string; it is already independently
         * owned. Keep it through the JVM thread join like the original copy. */
        char *text = raw_jvm[i];
        raw_jvm[i] = NULL;
        if (!launch_append_option(options, owned_opts, capacity, &opt_count, text)) goto cleanup;
    }
    if (!has_java_home) {
        char *home_opt = launch_concat_option("-Djava.home=", jre_home);
        if (!launch_append_option(options, owned_opts, capacity, &opt_count, home_opt)) goto cleanup;
    }
#ifdef OPENCORE_EXPERIMENTAL_SURFACE_READY
    int surface_w, surface_h;
    /* Same nominal 20 * 20ms upper wait, wake on valid width publication. */
    opencore_surface_wait_size(400, &surface_w, &surface_h);
#else
    for (int tries = 0; tries < 20 && opencore_surface_width() <= 0; tries++) {
        usleep(20000);
    }
    int surface_w, surface_h;
    opencore_surface_size(&surface_w, &surface_h);
#endif
    if (!has_win_width) {
        char buf[64];
        snprintf(buf, sizeof(buf), "-Dglfwstub.windowWidth=%d", surface_w > 0 ? surface_w : 1280);
        if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                  strdup(buf))) goto cleanup;
    }
    if (!has_win_height) {
        char buf[64];
        snprintf(buf, sizeof(buf), "-Dglfwstub.windowHeight=%d", surface_h > 0 ? surface_h : 720);
        if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                  strdup(buf))) goto cleanup;
    }
    enum NativeBridge bridge = native_bridge();
    if (bridge != BRIDGE_NONE) {
        /*
         * Binary translators (e.g. Houdini / libndk_translation on x86_64)
         * report zva_length == 0 (aborting in MacroAssembler::zero_blocks) and
         * loop on HotSpot JIT implicit-null-check SIGSEGV ucontext rewrites.
         * Native arm64 hardware skips this guard completely.
         */
        if (!has_unlock_diag && !has_implicit_null) {
            if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                      strdup("-XX:+UnlockDiagnosticVMOptions"))) goto cleanup;
        }
        if (!has_implicit_null) {
            if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                      strdup("-XX:-ImplicitNullChecks"))) goto cleanup;
        }
        if (!has_block_zeroing) {
            if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                      strdup("-XX:-UseBlockZeroing"))) goto cleanup;
        }
        /* Under Houdini the translated jspawnhelper aborts in Android fdsan.
         * Using the JDK's fork mode also avoids subsequent SIGSEGV exits
         * on the game's download threads. Respect explicit host settings. */
        if (bridge == BRIDGE_HOUDINI && !has_process_mode) {
            if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                      strdup(houdini_process_option))) goto cleanup;
        }
        if (!has_xint) {
            /* Houdini's translated C1 code can corrupt Fabric/MixinExtras
             * string operations during class remapping; run the game JVM
             * interpreted under binary translation only. */
            if (!launch_append_option(options, owned_opts, capacity, &opt_count,
                                      strdup("-Xint"))) goto cleanup;
        }
    }
    if ((size_t)opt_count >= capacity || opt_count == INT_MAX) goto cleanup;
    options[opt_count].optionString = "exit";
    options[opt_count].extraInfo = (void *)game_vm_exit;
    opt_count++;
    free_string_list(raw_jvm, (int)raw_jvm_count);
    raw_jvm = NULL;

    if (!launch_array_count(env, game_args, &game_count)) goto cleanup;
    game_list = launch_string_list(game_count);
    if (game_list == NULL) goto cleanup;
    for (jsize i = 0; i < game_count; i++) {
        /* No null pointer may reach the embedded VM's NewStringUTF. */
        if (!launch_copy_element(env, game_args, i, &game_list[i]) ||
            game_list[i] == NULL) goto cleanup;
    }
    /* Last ART check before starting the log/VM threads, including a
     * zero-argument list whose final successful calloc could race an
     * asynchronous pending exception. */
    if ((*env)->ExceptionCheck(env)) goto cleanup;

    int saved_out = dup(STDOUT_FILENO);
    int saved_err = dup(STDERR_FILENO);
    int pipe_fds[2] = {-1, -1};
    pthread_t reader;
    int reader_started = 0;
    if (pipe(pipe_fds) == 0) {
        dup2(pipe_fds[1], STDOUT_FILENO);
        dup2(pipe_fds[1], STDERR_FILENO);
        close(pipe_fds[1]);
        if (pthread_create(&reader, NULL, log_reader_thread, (void *)(intptr_t)pipe_fds[0]) == 0) {
            reader_started = 1;
        } else {
            close(pipe_fds[0]);
        }
    }

    __android_log_print(
        ANDROID_LOG_INFO, TAG, "JNI_CreateJavaVM from %s (%d opts, main=%s, %d game args)",
        jre_home, opt_count, main_cls_str, (int)game_count);

    JvmThreadArgs ctx;
    ctx.create_vm = create_vm;
    ctx.options = options;
    ctx.option_count = opt_count;
    ctx.main_class = main_cls_str;
    ctx.game_args = game_list;
    ctx.game_arg_count = (int)game_count;
    ctx.exit_code = -1;

    pthread_t jvm_thread;
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, 4 * 1024 * 1024);
    if (pthread_create(&jvm_thread, &attr, jvm_main_thread, &ctx) == 0) {
        pthread_join(jvm_thread, NULL);
    } else {
        emit_both("pthread_create for JVM thread failed");
    }
    pthread_attr_destroy(&attr);

    if (saved_out >= 0) {
        dup2(saved_out, STDOUT_FILENO);
        close(saved_out);
    }
    if (saved_err >= 0) {
        dup2(saved_err, STDERR_FILENO);
        close(saved_err);
    }
    if (reader_started) {
        pthread_join(reader, NULL);
    }
    result = ctx.exit_code;

cleanup:
    if (changed_cwd) {
        (void)chdir(original_cwd);
    }
    free_string_list(raw_jvm, (int)raw_jvm_count);
    free_string_list(owned_opts, opt_count);
    free(options);
    free_string_list(game_list, (int)game_count);
    free(binary);
    free(main_cls_str);
    free(workdir);
    return result;
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeLaunchJvm(
    JNIEnv *env, jobject thiz, jstring java_binary, jobjectArray jvm_args,
    jstring main_class, jobjectArray game_args, jobjectArray env_pairs, jstring working_dir) {
    pthread_mutex_lock(&g_game_vm_lock);
    if (g_game_launch_active || g_game_generation == UINTPTR_MAX) {
        pthread_mutex_unlock(&g_game_vm_lock);
        return -1;
    }
    ++g_game_generation;
    g_game_launch_active = 1;
    g_exit_phase = EXIT_NONE;
    pthread_mutex_unlock(&g_game_vm_lock);
    jint code = launch_game_jvm(env, thiz, java_binary, jvm_args, main_class,
                                game_args, env_pairs, working_dir);
    pthread_mutex_lock(&g_game_vm_lock);
    g_game_launch_active = 0;
    g_game_vm = NULL;
    g_exit_requested = 0;
    g_exit_phase = EXIT_NONE;
    pthread_mutex_unlock(&g_game_vm_lock);
    return code;
}

JNIEXPORT void JNICALL Java_io_opencore_core_Native_nativeRequestExitJvm(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    request_game_jvm_exit();
}

JNIEXPORT void JNICALL Java_io_opencore_core_Native_nativeKillJvm(
    JNIEnv *env, jobject thiz) {
    (void)env;
    (void)thiz;
    /* A forced stop must work even when shutdown hooks hang, but never
     * terminate an idle host after an already finished game. */
    pthread_mutex_lock(&g_game_vm_lock);
    if (g_game_launch_active) _exit(1);
    pthread_mutex_unlock(&g_game_vm_lock);
}

typedef struct {
    char *main_class;
    char **classpath;
    int cp_count;
    char **args;
    int arg_count;
} ProcessorTask;

typedef struct {
    CreateJavaVmFn create_vm;
    JavaVMOption *options;
    jint option_count;
    ProcessorTask *tasks;
    int task_count;
    int exit_code;
} ProcessorBatchArgs;

static int invoke_single_processor(JNIEnv *jvm_env, const ProcessorTask *task, int idx, int total) {
    __android_log_print(
        ANDROID_LOG_INFO, "opencore-proc",
        "processor [%d/%d] starting: %s (%d cp, %d args)",
        idx + 1, total, task->main_class, task->cp_count, task->arg_count);

    jclass file_cls = (*jvm_env)->FindClass(jvm_env, "java/io/File");
    jclass uri_cls = (*jvm_env)->FindClass(jvm_env, "java/net/URI");
    jclass url_cls = (*jvm_env)->FindClass(jvm_env, "java/net/URL");
    jclass ucl_cls = (*jvm_env)->FindClass(jvm_env, "java/net/URLClassLoader");
    jclass cl_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/ClassLoader");
    jclass cls_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/Class");
    jclass method_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/reflect/Method");
    jclass thread_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/Thread");
    jclass str_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/String");
    jclass str_arr_cls = (*jvm_env)->FindClass(jvm_env, "[Ljava/lang/String;");
    jclass obj_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/Object");

    if (file_cls == NULL || uri_cls == NULL || url_cls == NULL || ucl_cls == NULL ||
        cl_cls == NULL || cls_cls == NULL || method_cls == NULL || thread_cls == NULL ||
        str_cls == NULL || str_arr_cls == NULL || obj_cls == NULL) {
        describe_java_exception(jvm_env);
        return -10;
    }

    jmethodID file_ctor = (*jvm_env)->GetMethodID(jvm_env, file_cls, "<init>", "(Ljava/lang/String;)V");
    jmethodID file_to_uri = (*jvm_env)->GetMethodID(jvm_env, file_cls, "toURI", "()Ljava/net/URI;");
    jmethodID uri_to_url = (*jvm_env)->GetMethodID(jvm_env, uri_cls, "toURL", "()Ljava/net/URL;");
    jmethodID get_platform_cl = (*jvm_env)->GetStaticMethodID(
        jvm_env, cl_cls, "getPlatformClassLoader", "()Ljava/lang/ClassLoader;");
    jmethodID ucl_ctor = (*jvm_env)->GetMethodID(
        jvm_env, ucl_cls, "<init>", "([Ljava/net/URL;Ljava/lang/ClassLoader;)V");
    jmethodID ucl_close = (*jvm_env)->GetMethodID(jvm_env, ucl_cls, "close", "()V");
    jmethodID cl_load_class = (*jvm_env)->GetMethodID(
        jvm_env, cl_cls, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;");
    jmethodID cls_get_method = (*jvm_env)->GetMethodID(
        jvm_env, cls_cls, "getMethod", "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;");
    jmethodID method_invoke = (*jvm_env)->GetMethodID(
        jvm_env, method_cls, "invoke", "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;");
    jmethodID cur_thread = (*jvm_env)->GetStaticMethodID(
        jvm_env, thread_cls, "currentThread", "()Ljava/lang/Thread;");
    jmethodID set_ccl = (*jvm_env)->GetMethodID(
        jvm_env, thread_cls, "setContextClassLoader", "(Ljava/lang/ClassLoader;)V");

    jobjectArray urls = (*jvm_env)->NewObjectArray(jvm_env, task->cp_count, url_cls, NULL);
    for (int i = 0; i < task->cp_count; i++) {
        jstring path_str = (*jvm_env)->NewStringUTF(jvm_env, task->classpath[i]);
        jobject file_obj = (*jvm_env)->NewObject(jvm_env, file_cls, file_ctor, path_str);
        jobject uri_obj = (*jvm_env)->CallObjectMethod(jvm_env, file_obj, file_to_uri);
        jobject url_obj = (*jvm_env)->CallObjectMethod(jvm_env, uri_obj, uri_to_url);
        (*jvm_env)->SetObjectArrayElement(jvm_env, urls, i, url_obj);
        (*jvm_env)->DeleteLocalRef(jvm_env, url_obj);
        (*jvm_env)->DeleteLocalRef(jvm_env, uri_obj);
        (*jvm_env)->DeleteLocalRef(jvm_env, file_obj);
        (*jvm_env)->DeleteLocalRef(jvm_env, path_str);
        if ((*jvm_env)->ExceptionCheck(jvm_env)) {
            describe_java_exception(jvm_env);
            return -11;
        }
    }

    jobject parent_cl = (*jvm_env)->CallStaticObjectMethod(jvm_env, cl_cls, get_platform_cl);
    jobject loader = (*jvm_env)->NewObject(jvm_env, ucl_cls, ucl_ctor, urls, parent_cl);
    jobject thread = (*jvm_env)->CallStaticObjectMethod(jvm_env, thread_cls, cur_thread);
    if (thread != NULL && loader != NULL) {
        (*jvm_env)->CallVoidMethod(jvm_env, thread, set_ccl, loader);
    }

    int rc = 0;
    jstring main_name = (*jvm_env)->NewStringUTF(jvm_env, task->main_class);
    jobject target_cls = (*jvm_env)->CallObjectMethod(jvm_env, loader, cl_load_class, main_name);
    if ((*jvm_env)->ExceptionCheck(jvm_env) || target_cls == NULL) {
        describe_java_exception(jvm_env);
        rc = -12;
    } else {
        jobjectArray param_types = (*jvm_env)->NewObjectArray(jvm_env, 1, cls_cls, str_arr_cls);
        jstring main_str = (*jvm_env)->NewStringUTF(jvm_env, "main");
        jobject main_method = (*jvm_env)->CallObjectMethod(
            jvm_env, target_cls, cls_get_method, main_str, param_types);
        (*jvm_env)->DeleteLocalRef(jvm_env, main_str);
        (*jvm_env)->DeleteLocalRef(jvm_env, param_types);
        if ((*jvm_env)->ExceptionCheck(jvm_env) || main_method == NULL) {
            describe_java_exception(jvm_env);
            rc = -13;
        } else {
            jobjectArray str_args = (*jvm_env)->NewObjectArray(jvm_env, task->arg_count, str_cls, NULL);
            for (int i = 0; i < task->arg_count; i++) {
                jstring item = (*jvm_env)->NewStringUTF(jvm_env, task->args[i]);
                (*jvm_env)->SetObjectArrayElement(jvm_env, str_args, i, item);
                (*jvm_env)->DeleteLocalRef(jvm_env, item);
            }
            jobjectArray invoke_args = (*jvm_env)->NewObjectArray(jvm_env, 1, obj_cls, str_args);
            (void)(*jvm_env)->CallObjectMethod(jvm_env, main_method, method_invoke, NULL, invoke_args);
            if ((*jvm_env)->ExceptionCheck(jvm_env)) {
                describe_java_exception(jvm_env);
                rc = -14;
            }
            (*jvm_env)->DeleteLocalRef(jvm_env, invoke_args);
            (*jvm_env)->DeleteLocalRef(jvm_env, str_args);
            (*jvm_env)->DeleteLocalRef(jvm_env, main_method);
        }
        (*jvm_env)->DeleteLocalRef(jvm_env, target_cls);
    }
    (*jvm_env)->DeleteLocalRef(jvm_env, main_name);

    if (loader != NULL) {
        (*jvm_env)->CallVoidMethod(jvm_env, loader, ucl_close);
        (*jvm_env)->ExceptionClear(jvm_env);
        (*jvm_env)->DeleteLocalRef(jvm_env, loader);
    }
    if (thread != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, thread);
    if (parent_cl != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, parent_cl);
    if (urls != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, urls);

    __android_log_print(
        ANDROID_LOG_INFO, "opencore-proc",
        "processor [%d/%d] finished: %s (rc=%d)", idx + 1, total, task->main_class, rc);
    return rc;
}

static void *processor_batch_thread(void *arg) {
    ProcessorBatchArgs *ctx = (ProcessorBatchArgs *)arg;
    JavaVM *jvm = NULL;
    JNIEnv *jvm_env = NULL;

    JavaVMInitArgs vm_args;
    memset(&vm_args, 0, sizeof(vm_args));
    vm_args.version = JNI_VERSION_1_8;
    vm_args.nOptions = ctx->option_count;
    vm_args.options = ctx->options;
    vm_args.ignoreUnrecognized = JNI_TRUE;

    jint rc = ctx->create_vm(&jvm, (void **)&jvm_env, &vm_args);
    if (rc != JNI_OK || jvm == NULL || jvm_env == NULL) {
        __android_log_print(ANDROID_LOG_ERROR, "opencore-proc", "JNI_CreateJavaVM failed: %d", (int)rc);
        ctx->exit_code = -2;
        return NULL;
    }

    ctx->exit_code = 0;
    for (int i = 0; i < ctx->task_count; i++) {
        int step_rc = invoke_single_processor(jvm_env, &ctx->tasks[i], i, ctx->task_count);
        if (step_rc != 0) {
            ctx->exit_code = step_rc;
            break;
        }
    }
    fflush(stdout);
    fflush(stderr);
    /*
     * Do NOT call (*jvm)->DestroyJavaVM(jvm) here: Forge/NeoForge processors
     * (e.g. ForgeAutoRenamingTool) can leave non-daemon worker threads alive
     * after main() returns, which causes DestroyJavaVM() to block forever.
     * ProcessorService runs in a dedicated throwaway process (:opencore_processor)
     * that terminates immediately after returning the batch exit code via Binder.
     */
    (*jvm)->DetachCurrentThread(jvm);
    return NULL;
}

static char **dup_jstring_array(JNIEnv *env, jobjectArray arr, int *out_count) {
    jsize count = arr != NULL ? (*env)->GetArrayLength(env, arr) : 0;
    char **list = (char **)calloc((size_t)count + 1, sizeof(char *));
    for (jsize i = 0; i < count; i++) {
        jstring item = (jstring)(*env)->GetObjectArrayElement(env, arr, i);
        list[i] = dup_jstring(env, item);
        if (item != NULL) (*env)->DeleteLocalRef(env, item);
    }
    *out_count = (int)count;
    return list;
}

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeRunProcessors(
    JNIEnv *env,
    jobject thiz,
    jstring java_binary,
    jobjectArray main_classes,
    jobjectArray classpaths,
    jobjectArray arg_lists,
    jstring working_dir) {
    (void)thiz;
    char *binary = dup_jstring(env, java_binary);
    char *workdir = dup_jstring(env, working_dir);
    if (binary == NULL || main_classes == NULL) {
        free(binary);
        free(workdir);
        return -1;
    }

    jsize task_count = (*env)->GetArrayLength(env, main_classes);
    if (task_count <= 0) {
        free(binary);
        free(workdir);
        return 0;
    }

    char jre_home[1024];
    derive_jre_home(binary, jre_home, sizeof(jre_home));

    char original_cwd[PATH_MAX];
    int changed_cwd = 0;
    if (workdir != NULL && workdir[0] != '\0' && getcwd(original_cwd, sizeof(original_cwd)) != NULL) {
        if (chdir(workdir) == 0) changed_cwd = 1;
    }

    char libjvm_server[1200];
    char libjvm_lib[1200];
    snprintf(libjvm_server, sizeof(libjvm_server), "%s/lib/server/libjvm.so", jre_home);
    snprintf(libjvm_lib, sizeof(libjvm_lib), "%s/lib/libjvm.so", jre_home);
    preload_from_ld_path(getenv("LD_LIBRARY_PATH"), "libc++_shared.so");
    const char *jvm_candidates[] = {libjvm_server, libjvm_lib};
    void *jvm_handle = open_first(jvm_candidates, 2);
    if (jvm_handle == NULL) {
        const char *error = dlerror();
        __android_log_print(
            ANDROID_LOG_ERROR, "opencore-proc", "dlopen libjvm failed from %s: %s",
            jre_home, error ? error : "unknown");
        if (changed_cwd) (void)chdir(original_cwd);
        free(binary);
        free(workdir);
        return -1;
    }
    preload_jre_and_runtime_libraries(jre_home);

    CreateJavaVmFn create_vm = (CreateJavaVmFn)dlsym(jvm_handle, "JNI_CreateJavaVM");
    if (create_vm == NULL) {
        if (changed_cwd) (void)chdir(original_cwd);
        free(binary);
        free(workdir);
        return -1;
    }

    ProcessorTask *tasks = (ProcessorTask *)calloc((size_t)task_count, sizeof(ProcessorTask));
    for (jsize i = 0; i < task_count; i++) {
        jstring cls = (jstring)(*env)->GetObjectArrayElement(env, main_classes, i);
        tasks[i].main_class = dup_jstring(env, cls);
        if (cls != NULL) (*env)->DeleteLocalRef(env, cls);
        jobjectArray cp_arr = classpaths != NULL
            ? (jobjectArray)(*env)->GetObjectArrayElement(env, classpaths, i) : NULL;
        tasks[i].classpath = dup_jstring_array(env, cp_arr, &tasks[i].cp_count);
        if (cp_arr != NULL) (*env)->DeleteLocalRef(env, cp_arr);
        jobjectArray args_arr = arg_lists != NULL
            ? (jobjectArray)(*env)->GetObjectArrayElement(env, arg_lists, i) : NULL;
        tasks[i].args = dup_jstring_array(env, args_arr, &tasks[i].arg_count);
        if (args_arr != NULL) (*env)->DeleteLocalRef(env, args_arr);
    }

    JavaVMOption options[8];
    char *owned_opts[8];
    int opt_count = 0;
    char home_buf[1200];
    snprintf(home_buf, sizeof(home_buf), "-Djava.home=%s", jre_home);
    owned_opts[opt_count] = strdup("-Xmx768m");
    options[opt_count].optionString = owned_opts[opt_count];
    opt_count++;
    owned_opts[opt_count] = strdup("-Djava.awt.headless=true");
    options[opt_count].optionString = owned_opts[opt_count];
    opt_count++;
    owned_opts[opt_count] = strdup(home_buf);
    options[opt_count].optionString = owned_opts[opt_count];
    opt_count++;
    enum NativeBridge bridge = native_bridge();
    if (bridge != BRIDGE_NONE) {
        owned_opts[opt_count] = strdup("-XX:+UnlockDiagnosticVMOptions");
        options[opt_count].optionString = owned_opts[opt_count];
        opt_count++;
        owned_opts[opt_count] = strdup("-XX:-ImplicitNullChecks");
        options[opt_count].optionString = owned_opts[opt_count];
        opt_count++;
        owned_opts[opt_count] = strdup("-XX:-UseBlockZeroing");
        options[opt_count].optionString = owned_opts[opt_count];
        opt_count++;
        if (bridge == BRIDGE_HOUDINI) {
            owned_opts[opt_count] = strdup(houdini_process_option);
            options[opt_count].optionString = owned_opts[opt_count];
            opt_count++;
        }
    }

    int saved_out = dup(STDOUT_FILENO);
    int saved_err = dup(STDERR_FILENO);
    int pipe_fds[2] = {-1, -1};
    pthread_t reader;
    int reader_started = 0;
    if (pipe(pipe_fds) == 0) {
        dup2(pipe_fds[1], STDOUT_FILENO);
        dup2(pipe_fds[1], STDERR_FILENO);
        close(pipe_fds[1]);
        if (pthread_create(&reader, NULL, log_reader_thread, (void *)(intptr_t)pipe_fds[0]) == 0) {
            reader_started = 1;
        } else {
            close(pipe_fds[0]);
        }
    }

    ProcessorBatchArgs ctx;
    ctx.create_vm = create_vm;
    ctx.options = options;
    ctx.option_count = opt_count;
    ctx.tasks = tasks;
    ctx.task_count = (int)task_count;
    ctx.exit_code = -1;

    pthread_t proc_thread;
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, 4 * 1024 * 1024);
    if (pthread_create(&proc_thread, &attr, processor_batch_thread, &ctx) == 0) {
        pthread_join(proc_thread, NULL);
    }
    pthread_attr_destroy(&attr);

    if (saved_out >= 0) {
        dup2(saved_out, STDOUT_FILENO);
        close(saved_out);
    }
    if (saved_err >= 0) {
        dup2(saved_err, STDERR_FILENO);
        close(saved_err);
    }
    if (reader_started) {
        pthread_join(reader, NULL);
    }
    if (changed_cwd) {
        (void)chdir(original_cwd);
    }

    for (int i = 0; i < opt_count; i++) free(owned_opts[i]);
    for (jsize i = 0; i < task_count; i++) {
        free(tasks[i].main_class);
        free_string_list(tasks[i].classpath, tasks[i].cp_count);
        free_string_list(tasks[i].args, tasks[i].arg_count);
    }
    free(tasks);
    free(binary);
    free(workdir);
    return ctx.exit_code;
}
