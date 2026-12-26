// SPDX-License-Identifier: Apache-2.0
#ifndef GUEST_IO_H
#define GUEST_IO_H

// The two supported Linux ABIs use 64-bit longs and negative errno results.
long sys_read(long fd, void *buf, unsigned long size);
long sys_write(long fd, const void *buf, unsigned long size);
enum { INTERRUPTED = -4 };

static inline int write_all(long fd, const void *buf, unsigned long size) {
    const unsigned char *p = buf;
    while (size) {
        long n = sys_write(fd, p, size);
        if (n == INTERRUPTED) continue;
        if (n <= 0) return 1;
        p += n;
        size -= n;
    }
    return 0;
}

static inline int io_error(void) {
    static const char message[] = "I/O error\n";
    write_all(2, message, sizeof(message) - 1);
    return 1;
}

#endif
