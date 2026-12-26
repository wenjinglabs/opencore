/* Run with the Android NDK and adb on x86_64. */
#include "../gl_log.c"

static int calls;
static void driver(GLuint id, GLsizei cap, GLsizei *used, GLchar *dst) {
    calls++;
    if (id == 7 && cap >= 3) {
        memcpy(dst, "ok", 3);
        if (used) *used = 2;
    }
}

int main(void) {
    shader_log = program_log = driver;
    GLsizei count = -1;
    char out[3] = "XX";
    read_shader(7, 0, &count, out);
    read_program(7, 0, NULL, NULL);
    if (calls || count != 0 || strcmp(out, "XX")) {
        puts("FAIL: empty requests must return zero without a read or a buffer write");
        return 1;
    }
    read_shader(7, sizeof(out), &count, out);
    if (calls != 1 || count != 2 || strcmp(out, "ok")) {
        puts("FAIL: nonempty request was suppressed or changed");
        return 1;
    }
    read_program(7, sizeof(out), NULL, out);
    if (calls != 2) return 1;
    puts("PASS: shader and program log forwarding");
    return 0;
}
