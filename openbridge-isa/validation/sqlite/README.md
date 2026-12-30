# SQLite engine fixture

This is a small C caller linked to the unmodified SQLite 3.50.4 amalgamation,
not the sqlite3 shell. It opens a new `:memory:` database for each trusted SQL
argument. It does not test database files, locking, concurrency or extensions.

From the `openbridge-isa` directory (requires Python 3.9+, Zig 0.14.1 and Rust):

```sh
mkdir -p build
curl -fL https://sqlite.org/2025/sqlite-amalgamation-3500400.zip -o build/sqlite.zip
python3 -B validation/sqlite/build.py build/sqlite.zip
cargo build --release --locked --offline
python3 -B validation/sqlite/run.py
# On Linux x86-64/AArch64: compare the matching trusted ELF directly as well.
python3 -B validation/sqlite/run.py --native
```

The build script verifies the archive and the [published source digest](https://sqlite.org/releaselog/3_50_4.html).
Sources and ELF files stay in the ignored build directory. It compiles integer-only,
single-threaded static musl guests, with in-memory temp storage and loadable
extensions disabled. Clang may warn about unused floating-point conversions
in upstream code when using `SQLITE_OMIT_FLOATING_POINT`. This fixture tests
integer SQL, not floating-point behavior. The optional `--with-floating-point`
build leaves out `SQLITE_OMIT_FLOATING_POINT` and goes in `build/sqlite-fp`,
so the original integer-only gate remains unchanged. To build and exercise the FP-enabled fixture:

```sh
python3 -B validation/sqlite/build.py build/sqlite.zip --with-floating-point
python3 -B validation/sqlite/run.py --with-floating-point --native
```

This runs the same integer and error cases plus genuine REAL queries: arithmetic,
SQL NULL on division by zero and NaN, signed-zero equality, saturating SQL
integer casts, aggregation over stored negative and positive fractions,
integer conversion, comparisons and ordering. Expected stdout,
stderr and exit status are exact; the matching native ELF runs first when
`--native` is supplied. The fixture uses the same single-threaded,
in-memory restrictions; it is not a general floating-point conformance suite.

The script checks stdout, stderr and exit status in interpreter, JIT and auto
modes. It checks the version, a transaction and rollback (only 12 and 30
survive, yielding `2|42`; their quotients by -5 are -2 and -6), and the
expected error for an absent table. Passing a mode does not by itself imply
that the JIT accelerated the SQL.
