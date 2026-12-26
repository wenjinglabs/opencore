// SPDX-License-Identifier: Apache-2.0
#include "io.h"

int run(unsigned long argc, char **argv) {
    for (unsigned long i = 1; i < argc; ++i) {
        if (i > 1 && write_all(1, " ", 1)) return io_error();
        const char *arg = argv[i];
        unsigned long len = 0;
        while (arg[len]) ++len;
        if (write_all(1, arg, len)) return io_error();
    }
    return write_all(1, "\n", 1) ? io_error() : 0;
}
