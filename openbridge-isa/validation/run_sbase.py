#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Run unmodified sbase 0.1 programs against known outputs and compare engines."""

import argparse
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def cases():
    data = b"banana\napple\napple\ncat\tzoo\n"
    yield "true", [], b"", b"", 0
    yield "false", [], b"", b"", 1
    yield "basename", ["/tmp/demo.txt", ".txt"], b"", b"demo\n", 0
    yield "dirname", ["/tmp/demo.txt"], b"", b"/tmp\n", 0
    yield "echo", ["-n", "Hello", "世界"], b"", "Hello 世界".encode(), 0
    yield "printf", [r"%s\n", "hello"], b"", b"hello\n", 0
    binary = bytes(range(256)) * 513
    yield "cat", [], binary, binary, 0
    yield "wc", [], data, b"4 5 27\n", 0
    yield "wc", ["-m"], "你好\n".encode(), b"3\n", 0
    yield "rev", [], "A中🙂\nabc".encode(), "🙂中A\ncba".encode(), 0
    yield "head", ["-n", "2"], data, b"banana\napple\n", 0
    yield "uniq", [], data, b"banana\napple\ncat\tzoo\n", 0
    yield "expand", [], b"a\tb\n", b"a       b\n", 0
    yield "cut", ["-c", "1-2"], data, b"ba\nap\nap\nca\n", 0
    yield "cut", ["-f", "2"], b"a\tb\nc\td\n", b"b\nd\n", 0
    yield "tr", ["a-z", "A-Z"], data, data.upper(), 0
    yield "tr", ["-d", "a"], data, data.replace(b"a", b""), 0
    yield "fold", ["-w", "3"], b"abcdefg\n", b"abc\ndef\ng\n", 0
    yield "sort", ["-r"], b"b\na\nx\n", b"x\nb\na\n", 0
    # Repeated allocation, freeing and reuse of holes in guest memory.
    yield "sort", [], b"abc\nz\nx\n" * 500, b"abc\n"*500 + b"x\n"*500 + b"z\n"*500, 0
    yield "nl", [], b"a\nb\n", b"     1\ta\n     2\tb\n", 0
    yield "paste", ["-s", "-"], b"a\nb\n", b"a\tb\n", 0
    yield "test", ["123", "-lt", "456"], b"", b"", 0
    yield "test", ["a", "=", "b"], b"", b"", 1
    yield "tail", ["-n", "2"], data, b"apple\ncat\tzoo\n", 0
    yield "unexpand", [], b"        test\n", b"\ttest\n", 0
    yield "strings", [], b"alpha\nbeta\nxx\n", b"alpha\nbeta\n", 0
    yield "tee", [], binary, binary, 0
    yield "od", ["-An", "-tx1"], b"ABC\n", b"   41  42  43   a\n \n", 0
    yield "expr", ["27", "+", "15"], b"", b"42\n", 0
    yield "expr", ["-17", "/", "5"], b"", b"-3\n", 0
    yield "expr", ["-17", "%", "5"], b"", b"-2\n", 0
    yield "grep", ["-E", "^(ap|ba)"], data, b"banana\napple\napple\n", 0
    yield "grep", ["-i", "APPLE"], data, b"apple\napple\n", 0
    yield "grep", ["notfound"], data, b"", 1
    yield "sed", ["s/apple/pear/g"], data, data.replace(b"apple", b"pear"), 0
    yield "sed", ["-n", "1,2p"], data, b"banana\napple\n", 0
    yield "cksum", [], b"", b"4294967295 0\n", 0
    yield "cksum", [], b"123456789", b"930766865 9\n", 0
    yield "cksum", [], bytes(range(256)) * 40, b"495841855 10240\n", 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=ROOT / "build/aot/openbridge-isa")
    parser.add_argument("--sbase", type=Path, default=ROOT / "build/sbase")
    parser.add_argument("--jit-only", action="store_true", help="runner without linked kernels")
    args = parser.parse_args()
    modes = ["", "--jit", "--auto"]
    if not args.jit_only:
        modes.append("--aot")
    commands = set()
    checks = 0
    for arch in ("x64", "arm64"):
        for name, argv, data, expected, status in cases():
            commands.add(name)
            guest = args.sbase.resolve() / arch / name
            with tempfile.TemporaryFile() as source:
                source.write(data)
                baseline = None
                for mode in modes:
                    source.seek(0)
                    cmd = [str(args.runner.resolve()), "run", "--stats"]
                    if mode:
                        cmd.append(mode)
                    got = subprocess.run(cmd + [str(guest)] + argv, stdin=source,
                                         capture_output=True, timeout=30)
                    lines = got.stderr.splitlines()
                    if (got.returncode != status or got.stdout != expected
                            or len(lines) != 1 + bool(mode)
                            or not lines[0].startswith(b"openbridge-isa guest=")):
                        raise SystemExit(f"FAIL {arch} {name} {argv} {mode} exit {got.returncode}, "
                                         f"stdout {got.stdout[:80]!r}, expected {expected[:80]!r}, "
                                         f"stderr {got.stderr[:500]!r}")
                    if baseline is None:
                        baseline = lines[0]
                    if baseline != lines[0]:
                        raise SystemExit(f"{arch} {name} {mode}: inconsistent guest statistics")
                    if name == "cksum" and len(data) > 1024 and mode:
                        kind = b"jit" if mode == "--jit" or args.jit_only else b"aot"
                        if (kind + b"_loops=1 " not in lines[1]
                                or not re.search(rb"native_instructions=[1-9]\d*", lines[1])):
                            raise SystemExit(f"missing native cksum: {lines[1]!r}")
                        print(f"{arch} {name} {mode} {lines[1].decode()}")
                    checks += 1
    print(f"PASS: {checks} checks of {len(commands)} sbase utilities on both guest architectures")


if __name__ == "__main__":
    main()
