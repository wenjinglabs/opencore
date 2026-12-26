// SPDX-License-Identifier: Apache-2.0
#include "stream.h"

// Count newlines and starts of words, keeping the word state across reads.
static unsigned long lines, words, bytes;
static int in_word;

static int consume(unsigned long size) {
    bytes += size;
    for (unsigned long i = 0; i < size; ++i) {
        unsigned char c = buffer[i];
        lines += c == '\n';
        int space = c == ' ' || (c >= '\t' && c <= '\r');
        words += !space && !in_word;
        in_word = !space;
    }
    return 0;
}

static char *decimal(char *end, unsigned long value) {
    do {
        *--end = '0' + value % 10;
        value /= 10;
    } while (value);
    return end;
}

static int finish(void) {
    char out[3 * (20 + 1)]; // Each 64-bit count needs at most 20 digits.
    char *end = out + sizeof(out);
    char *p = end;
    *--p = '\n';
    p = decimal(p, bytes);
    *--p = ' ';
    p = decimal(p, words);
    *--p = ' ';
    p = decimal(p, lines);
    return write_all(1, p, end - p);
}
