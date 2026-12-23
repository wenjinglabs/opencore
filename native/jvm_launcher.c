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

static void preload_optional(const char *jre_home, const char *rel_path) {
    char full[1200];
    snprintf(full, sizeof(full), "%s/%s", jre_home, rel_path);
    (void)dlopen(full, RTLD_LAZY | RTLD_GLOBAL);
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
    preload_from_ld_path(ld_path, "libjsound.so");
    preload_from_ld_path(ld_path, "libjnidispatch.so");
    /* Do NOT preload renderer .so (e.g. libgl4es_114.so) before an EGLContext
     * exists; LWJGL loads it on the render thread after eglMakeCurrent. */
}

static int is_binary_translated_abi(void) {
    char bridge[PROP_VALUE_MAX];
    memset(bridge, 0, sizeof(bridge));
    if (__system_property_get("ro.dalvik.vm.native.bridge", bridge) <= 0) {
        return 0;
    }
    return bridge[0] != '\0' && strcmp(bridge, "0") != 0;
}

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

static void bind_system_class_loader(JNIEnv *jvm_env) {
    jclass cl_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/ClassLoader");
    jclass thread_cls = (*jvm_env)->FindClass(jvm_env, "java/lang/Thread");
    if (cl_cls == NULL || thread_cls == NULL) {
        (*jvm_env)->ExceptionClear(jvm_env);
        return;
    }
    jmethodID get_sys = (*jvm_env)->GetStaticMethodID(
        jvm_env, cl_cls, "getSystemClassLoader", "()Ljava/lang/ClassLoader;");
    jmethodID cur_thread = (*jvm_env)->GetStaticMethodID(
        jvm_env, thread_cls, "currentThread", "()Ljava/lang/Thread;");
    jmethodID set_ccl = (*jvm_env)->GetMethodID(
        jvm_env, thread_cls, "setContextClassLoader", "(Ljava/lang/ClassLoader;)V");
    if (get_sys != NULL && cur_thread != NULL && set_ccl != NULL) {
        jobject sys_cl = (*jvm_env)->CallStaticObjectMethod(jvm_env, cl_cls, get_sys);
        jobject thread = (*jvm_env)->CallStaticObjectMethod(jvm_env, thread_cls, cur_thread);
        if (sys_cl != NULL && thread != NULL) {
            (*jvm_env)->CallVoidMethod(jvm_env, thread, set_ccl, sys_cl);
        }
        if (sys_cl != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, sys_cl);
        if (thread != NULL) (*jvm_env)->DeleteLocalRef(jvm_env, thread);
    }
    (*jvm_env)->ExceptionClear(jvm_env);
    (*jvm_env)->DeleteLocalRef(jvm_env, cl_cls);
    (*jvm_env)->DeleteLocalRef(jvm_env, thread_cls);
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

    jint rc = ctx->create_vm(&jvm, (void **)&jvm_env, &vm_args);
    if (rc != JNI_OK || jvm == NULL || jvm_env == NULL) {
        char msg[256];
        snprintf(msg, sizeof(msg), "JNI_CreateJavaVM failed: %d", (int)rc);
        emit_both(msg);
        ctx->exit_code = -2;
        return NULL;
    }

    emit_both("HotSpot JVM created via JNI_CreateJavaVM");
    bind_system_class_loader(jvm_env);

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

    jclass main_cls = (*jvm_env)->FindClass(jvm_env, slash_class);
    if (main_cls == NULL) {
        char msg[512];
        snprintf(msg, sizeof(msg), "FindClass failed: %s", slash_class);
        emit_both(msg);
        describe_java_exception(jvm_env);
        free(slash_class);
        (*jvm)->DestroyJavaVM(jvm);
        ctx->exit_code = 1;
        return NULL;
    }
    free(slash_class);

    jmethodID main_mid = (*jvm_env)->GetStaticMethodID(
        jvm_env, main_cls, "main", "([Ljava/lang/String;)V");
    if (main_mid == NULL) {
        emit_both("GetStaticMethodID main([Ljava/lang/String;)V failed");
        describe_java_exception(jvm_env);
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

JNIEXPORT jint JNICALL Java_io_opencore_core_Native_nativeLaunchJvm(
    JNIEnv *env,
    jobject thiz,
    jstring java_binary,
    jobjectArray jvm_args,
    jstring main_class,
    jobjectArray game_args,
    jobjectArray env_pairs,
    jstring working_dir) {
    (void)thiz;
    char *binary = dup_jstring(env, java_binary);
    char *main_cls_str = dup_jstring(env, main_class);
    if (binary == NULL || main_cls_str == NULL) {
        free(binary);
        free(main_cls_str);
        return -1;
    }
    char *workdir = dup_jstring(env, working_dir);

    jsize env_count = env_pairs != NULL ? (*env)->GetArrayLength(env, env_pairs) : 0;
    for (jsize i = 0; i < env_count; i++) {
        jstring pair = (jstring)(*env)->GetObjectArrayElement(env, env_pairs, i);
        char *entry = dup_jstring(env, pair);
        if (pair != NULL) (*env)->DeleteLocalRef(env, pair);
        if (entry != NULL) {
            char *eq = strchr(entry, '=');
            if (eq != NULL) {
                *eq = '\0';
                setenv(entry, eq + 1, 1);
            }
            free(entry);
        }
    }

    char original_cwd[PATH_MAX];
    int changed_cwd = 0;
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

    const char *jvm_candidates[] = {libjvm_server, libjvm_lib};
    void *jvm_handle = open_first(jvm_candidates, 2);
    if (jvm_handle == NULL) {
        const char *err = dlerror();
        char msg[512];
        snprintf(msg, sizeof(msg), "dlopen libjvm failed from %s: %s", jre_home, err ? err : "unknown");
        emit_both(msg);
        if (changed_cwd) (void)chdir(original_cwd);
        free(binary);
        free(main_cls_str);
        free(workdir);
        return -1;
    }
    preload_jre_and_runtime_libraries(jre_home);

    CreateJavaVmFn create_vm = (CreateJavaVmFn)dlsym(jvm_handle, "JNI_CreateJavaVM");
    if (create_vm == NULL) {
        const char *err = dlerror();
        char msg[512];
        snprintf(msg, sizeof(msg), "dlsym JNI_CreateJavaVM failed: %s", err ? err : "unknown");
        emit_both(msg);
        if (changed_cwd) (void)chdir(original_cwd);
        free(binary);
        free(main_cls_str);
        free(workdir);
        return -1;
    }

    jsize raw_jvm_count = jvm_args != NULL ? (*env)->GetArrayLength(env, jvm_args) : 0;
    char **raw_jvm = (char **)calloc((size_t)raw_jvm_count + 1, sizeof(char *));
    for (jsize i = 0; i < raw_jvm_count; i++) {
        jstring item = (jstring)(*env)->GetObjectArrayElement(env, jvm_args, i);
        raw_jvm[i] = dup_jstring(env, item);
        if (item != NULL) (*env)->DeleteLocalRef(env, item);
    }

    JavaVMOption *options = (JavaVMOption *)calloc((size_t)raw_jvm_count + 10, sizeof(JavaVMOption));
    char **owned_opts = (char **)calloc((size_t)raw_jvm_count + 10, sizeof(char *));
    int opt_count = 0;
    int has_java_home = 0;
    int has_block_zeroing = 0;
    int has_unlock_diag = 0;
    int has_implicit_null = 0;
    int has_win_width = 0;
    int has_win_height = 0;
    for (jsize i = 0; i < raw_jvm_count; i++) {
        if (raw_jvm[i] == NULL || raw_jvm[i][0] == '\0') continue;
        if ((strcmp(raw_jvm[i], "-cp") == 0 || strcmp(raw_jvm[i], "-classpath") == 0) &&
            i + 1 < raw_jvm_count && raw_jvm[i + 1] != NULL) {
            size_t len = strlen("-Djava.class.path=") + strlen(raw_jvm[i + 1]) + 1;
            char *cp_opt = (char *)malloc(len);
            snprintf(cp_opt, len, "-Djava.class.path=%s", raw_jvm[i + 1]);
            owned_opts[opt_count] = cp_opt;
            options[opt_count].optionString = cp_opt;
            opt_count++;
            i++;
            continue;
        }
        if (strncmp(raw_jvm[i], "-Djava.home=", 12) == 0) has_java_home = 1;
        if (strstr(raw_jvm[i], "UseBlockZeroing") != NULL) has_block_zeroing = 1;
        if (strstr(raw_jvm[i], "UnlockDiagnosticVMOptions") != NULL) has_unlock_diag = 1;
        if (strstr(raw_jvm[i], "ImplicitNullChecks") != NULL) has_implicit_null = 1;
        if (strncmp(raw_jvm[i], "-Dglfwstub.windowWidth=", 23) == 0) has_win_width = 1;
        if (strncmp(raw_jvm[i], "-Dglfwstub.windowHeight=", 24) == 0) has_win_height = 1;
        owned_opts[opt_count] = strdup(raw_jvm[i]);
        options[opt_count].optionString = owned_opts[opt_count];
        opt_count++;
    }
    if (!has_java_home) {
        size_t len = strlen("-Djava.home=") + strlen(jre_home) + 1;
        char *home_opt = (char *)malloc(len);
        snprintf(home_opt, len, "-Djava.home=%s", jre_home);
        owned_opts[opt_count] = home_opt;
        options[opt_count].optionString = home_opt;
        opt_count++;
    }
    for (int tries = 0; tries < 20 && opencore_surface_width() <= 0; tries++) {
        usleep(20000);
    }
    int surface_w = opencore_surface_width();
    int surface_h = opencore_surface_height();
    if (!has_win_width) {
        char buf[64];
        snprintf(buf, sizeof(buf), "-Dglfwstub.windowWidth=%d", surface_w > 0 ? surface_w : 1280);
        owned_opts[opt_count] = strdup(buf);
        options[opt_count].optionString = owned_opts[opt_count];
        opt_count++;
    }
    if (!has_win_height) {
        char buf[64];
        snprintf(buf, sizeof(buf), "-Dglfwstub.windowHeight=%d", surface_h > 0 ? surface_h : 720);
        owned_opts[opt_count] = strdup(buf);
        options[opt_count].optionString = owned_opts[opt_count];
        opt_count++;
    }
    if (is_binary_translated_abi()) {
        /*
         * Binary translators (e.g. Houdini / libndk_translation on x86_64)
         * report zva_length == 0 (aborting in MacroAssembler::zero_blocks) and
         * loop on HotSpot JIT implicit-null-check SIGSEGV ucontext rewrites.
         * Native arm64 hardware skips this guard completely.
         */
        if (!has_unlock_diag && !has_implicit_null) {
            owned_opts[opt_count] = strdup("-XX:+UnlockDiagnosticVMOptions");
            options[opt_count].optionString = owned_opts[opt_count];
            opt_count++;
        }
        if (!has_implicit_null) {
            owned_opts[opt_count] = strdup("-XX:-ImplicitNullChecks");
            options[opt_count].optionString = owned_opts[opt_count];
            opt_count++;
        }
        if (!has_block_zeroing) {
            owned_opts[opt_count] = strdup("-XX:-UseBlockZeroing");
            options[opt_count].optionString = owned_opts[opt_count];
            opt_count++;
        }
    }
    free_string_list(raw_jvm, (int)raw_jvm_count);

    jsize game_count = game_args != NULL ? (*env)->GetArrayLength(env, game_args) : 0;
    char **game_list = (char **)calloc((size_t)game_count + 1, sizeof(char *));
    for (jsize i = 0; i < game_count; i++) {
        jstring item = (jstring)(*env)->GetObjectArrayElement(env, game_args, i);
        game_list[i] = dup_jstring(env, item);
        if (item != NULL) (*env)->DeleteLocalRef(env, item);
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
    if (changed_cwd) {
        (void)chdir(original_cwd);
    }

    free_string_list(owned_opts, opt_count);
    free(options);
    free_string_list(game_list, (int)game_count);
    free(binary);
    free(main_cls_str);
    free(workdir);
    return ctx.exit_code;
}
