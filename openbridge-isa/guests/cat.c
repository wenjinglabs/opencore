// SPDX-License-Identifier: Apache-2.0
#include "stream.h"

static int consume(unsigned long size) {
    return write_all(1, buffer, size);
}

static int finish(void) {
    return 0;
}
