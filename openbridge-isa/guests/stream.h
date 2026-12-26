// SPDX-License-Identifier: Apache-2.0
#ifndef GUEST_STREAM_H
#define GUEST_STREAM_H
#include "io.h"

static unsigned char buffer[4096];
static int consume(unsigned long size);
static int finish(void);

static inline char *decimal(char *end, unsigned long value) {
    do {
        *--end = '0' + value % 10;
        value /= 10;
    } while (value);
    return end;
}

static int stream(void) {
    for (;;) {
        long n = sys_read(0, buffer, sizeof(buffer));
        if (n == INTERRUPTED) continue;
        if (n < 0) return io_error();
        if (n == 0) return finish() ? io_error() : 0;
        if (consume(n)) return io_error();
    }
}

#ifndef CUSTOM_ARGUMENTS
int run(unsigned long argc, char **argv) {
    (void)argv;
    if (argc > 1) {
        static const char message[] = "expected stdin only\n";
        write_all(2, message, sizeof(message) - 1);
        return 2;
    }
    return stream();
}
#endif
#endif
