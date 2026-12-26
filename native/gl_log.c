/* OpenCore x86_64 emulator GL log adapter, Apache-2.0.
 * LWJGL loads this after EGL is current. Use the selected renderer for all GL
 * calls and avoid Fastpipe readback when the caller supplies no buffer space. */
#include <GLES3/gl3.h>
#include <android/log.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef void *(*Lookup)(const char *);
typedef void (*GetLog)(GLuint, GLsizei, GLsizei *, GLchar *);
static pthread_once_t once = PTHREAD_ONCE_INIT;
static void *library;
static Lookup lookup;
static GetLog shader_log, program_log;

static void *resolve(const char *name) {
    void *symbol = lookup ? lookup(name) : NULL;
    return symbol ? symbol : dlsym(library, name);
}

static void init_renderer(void) {
    const char *name = getenv("LIBGL_NAME");
    if (!name || !*name) return;
    if (strchr(name, '/')) {
        library = dlopen(name, RTLD_NOW | RTLD_LOCAL);
    } else {
        const char *paths = getenv("LD_LIBRARY_PATH");
        char *copy = paths ? strdup(paths) : NULL;
        char *next = copy;
        while (next && !library) {
            char *dir = strsep(&next, ":");
            char path[4096];
            if (dir[0] != '/') continue;
            int n = snprintf(path, sizeof(path), "%s/%s", dir, name);
            if (n > 0 && n < (int)sizeof(path)) library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
        }
        free(copy);
    }
    if (!library) {
        __android_log_print(ANDROID_LOG_ERROR, "opencore-gl", "Renderer unavailable: %s", name);
        return;
    }
    lookup = (Lookup)dlsym(library, "glXGetProcAddress");
    if (!lookup) lookup = (Lookup)dlsym(library, "glXGetProcAddressARB");
    shader_log = (GetLog)resolve("glGetShaderInfoLog");
    program_log = (GetLog)resolve("glGetProgramInfoLog");
    __android_log_print(ANDROID_LOG_INFO, "opencore-gl", "Using %s for Fastpipe", name);
}

/* Some clients query an empty log with size=0. On Fastpipe, even a
 * zero-byte read can abort the render thread. All other calls (including
 * invalid negative sizes) belong to the real driver. */
static void read_log(GetLog read, GLuint id, GLsizei size, GLsizei *used, GLchar *dst) {
    if (size == 0) {
        if (used) *used = 0;
        return;
    }
    read(id, size, used, dst);
}

static void read_shader(GLuint id, GLsizei size, GLsizei *used, GLchar *dst) {
    read_log(shader_log, id, size, used, dst);
}

static void read_program(GLuint id, GLsizei size, GLsizei *used, GLchar *dst) {
    read_log(program_log, id, size, used, dst);
}

void *glXGetProcAddress(const char *name) {
    pthread_once(&once, init_renderer);
    if (!name || !library) return NULL;
    if (shader_log && !strcmp(name, "glGetShaderInfoLog")) return (void *)read_shader;
    if (program_log && !strcmp(name, "glGetProgramInfoLog")) return (void *)read_program;
    return resolve(name);
}
