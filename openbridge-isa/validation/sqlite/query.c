/* SPDX-License-Identifier: Apache-2.0
 * Trust the input SQL. This is an engine fixture, not the upstream CLI. */
#include "sqlite3.h"
#include <stdio.h>

static int print_row(void *unused, int columns, char **values, char **names) {
    (void)unused;
    (void)names;
    for (int i = 0; i < columns; ++i) {
        if ((i && putchar('|') == EOF) || fputs(values[i] ? values[i] : "", stdout) == EOF)
            return 1;
    }
    return putchar('\n') == EOF;
}

int main(int argc, char **argv) {
    sqlite3 *db = NULL;
    char *error = NULL;
    if (argc != 2) return 2;
    int rc = sqlite3_open(":memory:", &db);
    if (rc == SQLITE_OK)
        rc = sqlite3_exec(db, argv[1], print_row, NULL, &error);
    if (rc != SQLITE_OK)
        fprintf(stderr, "SQLite: %s\n", error ? error : sqlite3_errstr(rc));
    sqlite3_free(error);
    int closed = sqlite3_close(db);
    return rc == SQLITE_OK && closed == SQLITE_OK && fflush(stdout) == 0 ? 0 : 1;
}
