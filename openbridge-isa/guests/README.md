# Run static Linux programs with OpenBridge ISA

[中文使用说明](../README.md)

The standalone Rust CLI interprets a subset of x86-64 and AArch64 machine instructions on either host architecture. The loader starts at the entry point recorded in the ELF header. It decodes basic blocks on demand and caches them for the lifetime of the process. The separate function translation API emits native code for small functions. The ELF runner currently uses the interpreter throughout.

## Quick start

Start in the repository root with Rust 1.88 or later, Cargo, Bash and Zig 0.14.1. Set `ZIG` to an absolute executable path if needed. Zig builds the examples. The runner itself needs no cross-compiler, VM or third-party Rust crates.

```sh
cd openbridge-isa
cargo build --locked --offline --release
bash guests/build.sh
BIN=build/cargo/release/openbridge-isa
"$BIN" run build/guests/arm64/echo 'hello world' |
    "$BIN" run build/guests/x64/upper
# HELLO WORLD
printf 'one two\nthree\n' | "$BIN" run --stats build/guests/arm64/wc
# 2 3 14
"$BIN" run build/guests/x64/cat < README.md
```

The four examples are standalone C programs with a small Linux ABI entry point for each architecture. `echo` joins arguments literally and appends a newline. `cat` copies bytes. `upper` converts ASCII lowercase letters. `wc` counts newlines, words separated by ASCII whitespace and bytes. The three stream programs take input from stdin only. Use shell redirection to read a file.

## Build your own program

From `openbridge-isa/`, write a freestanding C file that exports `int run(unsigned long argc, char **argv)`. The included startup code passes the program path as `argv[0]` and exits with your return value. [io.h](io.h) provides `sys_read`, `sys_write` and a helper that retries interrupted and short writes.

```sh
mkdir -p build
cat >build/hello.c <<'C'
#include "io.h"

int run(unsigned long argc, char **argv) {
    (void)argv;
    if (argc != 1) return 2;
    static const char message[] = "OpenBridge works!\n";
    if (write_all(1, message, sizeof(message) - 1)) return 1;
    return 42;
}
C
bash guests/build.sh build/hello.c
for arch in x64 arm64; do
    status=0
    build/cargo/release/openbridge-isa run "build/guests/$arch/custom" || status=$?
    echo "exit $status"
done
```

Both builds print `OpenBridge works!` followed by the shell reporting `exit 42`. Passing a source path replaces the two `custom` binaries and leaves the four sample programs intact. Compiler versions and optimization settings affect which instructions are emitted. Even a small C change may require another opcode.

## Execution contract

```text
openbridge-isa run [--stats] [--max-steps N] [--] FILE [ARG...]
```

- Use trusted little-endian ELF64 static `ET_EXEC` files only. The loader rejects dynamic linking, PIE, TLS, overlapping segments, writable executable segments and executable stacks. The process receives an aligned stack with arguments, an empty environment and a minimal auxiliary vector.
- The implemented integer, control-flow and memory operations are defined in [x64.rs](../src/runner/x64.rs) and [arm64.rs](../src/runner/arm64.rs). The runner supplies Linux `read` on stdin, `write` on stdout and stderr, `exit` and `exit_group`. Each transfer is capped at 64 KiB. General libc programs, Windows binaries, GUI applications and games are outside this subset. This tool offers no security sandbox.
- Limits are 16 MiB of input ELF, 64 program headers, 64 MiB of guest mappings including a 1 MiB stack, and 250 million guest instructions by default. The instruction budget cannot interrupt blocking I/O. The direct-mapped cache has 256 slots of up to 24 decoded instructions each.
- The CLI returns the guest exit status or reports a runner failure on stderr with status 125. Use `--stats` before the path to report instruction count, cache hits, block decodes, syscall count and guest mapping size. Host RSS must be measured separately.

## Verify

```sh
cargo test --locked --offline
python3 -B validation/run_guests.py
```

The second command uses Python 3.9+ to check both sets of compiled ELF files, including binary data, argument handling, read boundaries and error paths. To check a different build, pass `--runner PATH --guests DIR` with `x64/` and `arm64/` under that directory.

## Measure speed and memory

The release build uses one code generation unit and full link-time optimization. Allow extra build time. The interpreter counts instructions per block and stores the fall-through address at decode time. It skips unobserved x64 flag calculations and precomputes ARM64 condition masks. Regular ELF files are read directly into their final segments. Non-seekable input still uses a bounded buffer.

Run these commands from `openbridge-isa/` on macOS or Linux after building the examples. The optional large-image fixture adds two 12 MiB files under `build/guests` and preserves existing `custom` programs.

```sh
python3 -B validation/bench_guests.py
bash guests/build.sh --large-image
python3 -B validation/bench_guests.py --large-image --runs 15 --baseline /path/to/previous/openbridge-isa
```

The benchmark alternates the two binaries, verifies the output and instruction count, then reports median elapsed time including startup and maximum child RSS in KiB. For a single build omit `--baseline`. The stream benchmarks use 1 MiB of input. The large-image test reads the first and last bytes of a file-backed data segment and prints `AZ`. See [measurements and methodology](../README.md#性能与内存) for the Apple Silicon results.
