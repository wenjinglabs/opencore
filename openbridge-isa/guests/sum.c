// SPDX-License-Identifier: Apache-2.0
#include "stream.h"

// Sum the unsigned byte values, modulo 2^64, across every input block.
static unsigned long total;

static int consume(unsigned long size) {
    for (unsigned long i = 0; i < size; ++i) total += buffer[i];
    return 0;
}

static int finish(void) {
    char out[21];
    char *end = out + sizeof(out);
    end[-1] = '\n';
    char *p = decimal(end - 1, total);
    return write_all(1, p, end - p);
}
