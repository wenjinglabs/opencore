// SPDX-License-Identifier: Apache-2.0
// Measure loader peak RSS separately from stream processing. Use both ends of
// a file-backed segment so it cannot be replaced with an empty BSS allocation.
#include "io.h"

enum { SIZE = 12 * 1024 * 1024 };
static const unsigned char data[SIZE] = {'A', [SIZE - 1] = 'Z'};

int run(unsigned long argc, char **argv) {
    (void)argc;
    (void)argv;
    return write_all(1, data, 1) || write_all(1, data + SIZE - 1, 1);
}
