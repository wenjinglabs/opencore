// SPDX-License-Identifier: Apache-2.0
// Replace one byte with another. No ranges, escapes or character classes.
#define CUSTOM_ARGUMENTS
#include "stream.h"

static unsigned char from, to;

int run(unsigned long argc, char **argv) {
    if (argc != 3 || !argv[1][0] || argv[1][1] || !argv[2][0] || argv[2][1]) {
        static const char message[] = "expected two single bytes\n";
        write_all(2, message, sizeof(message) - 1);
        return 2;
    }
    from = argv[1][0];
    to = argv[2][0];
    return stream();
}

static int consume(unsigned long size) {
    for (unsigned long i = 0; i < size; ++i) {
        unsigned char c = buffer[i];
        buffer[i] = c == from ? to : c;
    }
    return write_all(1, buffer, size);
}

static int finish(void) {
    return 0;
}
