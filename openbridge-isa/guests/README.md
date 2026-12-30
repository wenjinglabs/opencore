# Run static Linux programs with OpenBridge ISA

[中文使用说明](../README.md)

The standalone Rust CLI interprets a subset of x86-64 and AArch64 machine instructions on either host architecture. The loader starts at the entry point recorded in the ELF header. It decodes basic blocks on demand and caches them for the lifetime of the process. The separate function translation API emits native code for small functions. The ELF runner defaults to the interpreter. Optional JIT and AOT modes translate eligible counted loops to native code.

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

The seven examples are standalone C programs with a small Linux ABI entry point for each architecture. `echo` joins arguments literally and appends a newline. `cat` copies bytes. `upper` converts ASCII lowercase letters. `wc` counts newlines, words separated by ASCII whitespace and bytes. `sum` prints the unsigned byte sum modulo 2⁶⁴ in decimal, which differs from the system `sum` checksum. `lower` converts ASCII uppercase letters. `tr` takes two single-byte arguments and replaces the first byte with the second. All examples except `echo` consume stdin. Use shell redirection to read a file.

## Run unmodified sbase tools

The optional [sbase 0.1](https://core.suckless.org/sbase/) build requires Zig 0.14.1, Python 3.9+, Make and tar. Use `bash guests/sbase.sh` to download the [official archive](https://dl.suckless.org/sbase/sbase-0.1.tar.gz) with curl, or pass the path to a local copy to work offline. The script verifies the pinned [SHA-256](https://dl.suckless.org/sbase/sha256sums.txt) before extraction. It leaves the upstream source archive and license under `build/sbase/`. Cargo builds do not download anything.

After the quick start, run these commands from the module directory.

```sh
bash guests/sbase.sh
bash guests/aot.sh
BIN=build/aot/openbridge-isa
printf 'pear\napple\napple\nbanana\n' |
    "$BIN" run --auto build/sbase/x64/grep -E '^(ap|ba)' |
    "$BIN" run --auto build/sbase/arm64/sort |
    "$BIN" run --auto build/sbase/x64/uniq -c
python3 -B validation/run_sbase.py
python3 -B validation/bench_guests.py --native --runner "$BIN" --sbase build/sbase --runs 15
```

The [test cases](../validation/run_sbase.py) check 28 tools on both architectures, including regex matching and substitution, UTF-8, sorting, binary transfers and exit codes. They cover selected options and inputs. Programs under `build/sbase` use their upstream command-line interfaces. The smaller examples under `build/guests` have different behavior even when they share a name. Use shell redirection for files. Avoid narrow `fold` widths with tabbed input, which can trigger repeated output in the upstream program. Floating-point programs such as `seq` are outside this subset.

## Run native loops

Use `--jit` with the ordinary release build or run the following steps after the quick start to also enable AOT. The script builds a separate runner for the local host and links ten kernels from the two guest builds of `wc`, `sum`, `upper`, `lower` and `tr`. If both sbase `cksum` files exist, their kernels are linked too.

```sh
bash guests/aot.sh
BIN=build/aot/openbridge-isa
python3 -c 'import sys; sys.stdout.buffer.write(b"one two\n"*131072)' > build/input.txt
"$BIN" run --auto --stats build/guests/x64/wc < build/input.txt
# 131072 262144 1048576
"$BIN" run --aot --stats build/guests/arm64/sum < build/input.txt
# 93061120
python3 -B validation/run_native.py
python3 -B validation/bench_guests.py --native --runner "$BIN" --runs 15
```

- `--jit` tries to compile a candidate loop on the 16th visit. Code pages transition from writable to executable. If mapping or protection changes fail, execution continues in the interpreter.
- `--aot` checks for a linked kernel on the first visit and interprets unmatched loops. It never generates executable memory at runtime. A runner without any linked kernels reports an error and exits with status 125.
- `--auto` checks for linked code on the 16th visit, then tries JIT if needed. Omit all three flags to keep the interpreter. With `--stats`, check `native_instructions` to see how many guest instructions actually ran in native code.
- Both guest frontends share a verified intermediate representation. Eligible loops fit in one basic block, have a fixed bound and a 64-bit counter stepping by one, and may read at most one byte per iteration from a checked consecutive slice. An iteration may write back to that same byte before advancing, or read an eight-byte entry from a separate checked table with a proven byte-sized index. Other memory patterns and system calls stay in the interpreter. Each batch preserves the last iteration for exact flag reconstruction. The runner tracks up to 64 candidate addresses and attempts kernel selection at most eight times per run. A decoded block eviction leaves an existing kernel intact.
- To replace the default inputs, run `bash guests/aot.sh build/guests/x64/custom` from the module directory and optionally append more ELF paths. The script accepts up to 32 files, links up to 32 distinct kernels and fails if no loop qualifies. The resulting runner can be reused across launches. It matches verified operations at runtime, independent of the filename. There is no persistent JIT cache or whole-program AOT.
- Tested with Apple Silicon macOS and x86-64 and ARM64 Linux VMs. The native tests require permission to create executable code at runtime. For the ordinary release build use `python3 -B validation/run_native.py --runner build/cargo/release/openbridge-isa --jit-only`.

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

Both builds print `OpenBridge works!` followed by the shell reporting `exit 42`. Passing a source path replaces the two `custom` binaries and leaves the seven sample programs intact. Compiler versions and optimization settings affect which instructions are emitted. Even a small C change may require another opcode.

## Execution contract

```text
openbridge-isa run [--jit|--aot|--auto] [--stats] [--max-steps N] [--] FILE [ARG...]
```

- Use trusted little-endian ELF64 static `ET_EXEC` files only. The loader rejects dynamic linking, PIE, TLS, overlapping segments, writable executable segments and executable stacks. The process receives an aligned stack with arguments, an empty environment and a minimal auxiliary vector.
- The implemented integer, control-flow and memory operations are defined in [x64.rs](../src/runner/x64.rs) and [arm64.rs](../src/runner/arm64.rs). The interpreter includes selected integer vector operations, scalar floating-point instructions, single-thread synchronization and guest thread-pointer access. The floating-point subset assumes the default rounding and masked exceptions; FP status/control registers and exact NaN payload propagation are not implemented. See the [SQLite fixtures](../validation/sqlite/README.md) for the tested REAL queries. The [Linux ABI subset](../src/runner/linux.rs) covers standard streams, vectored I/O, guest descriptor closure and exit. Transfers are capped at 64 KiB and 1024 iovecs. The program break is fixed. Private anonymous data mappings support limited protection changes and unmapping within one region. Executable anonymous mappings, arbitrary file access, networking, threads, general floating point, full SIMD, Windows binaries, GUI applications and games remain outside this subset. This tool offers no security sandbox.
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
