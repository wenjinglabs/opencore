// SPDX-License-Identifier: Apache-2.0
#include "stream.h"

static int consume(unsigned long size) {
    for (unsigned long i = 0; i < size; ++i) {
        unsigned char c = buffer[i];
        if (c >= 'a' && c <= 'z') buffer[i] = c - ('a' - 'A');
    }
    return write_all(1, buffer, size);
}

static int finish(void) {
    return 0;
}
