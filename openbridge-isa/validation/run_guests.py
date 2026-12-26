#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Black-box checks for the CLI against both sets of static Linux guests."""

import argparse
from pathlib import Path
import re
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
USAGE = b"openbridge-isa: usage: openbridge-isa run [--jit|--aot|--auto] [--stats] [--max-steps N] [--] FILE [ARG...]\n"


def inputs():
    yield b""
    yield b"\t\n\v\f\r "
    yield "Grüße 世界\nlast line".encode()
    yield b"\x00a\x00z\xff \n\n"
    yield bytes(range(256)) * 41
    for length in (4095, 4096, 4097):
        yield b"x" * length
    # A single word continues across two full reads.
    yield b"one " + b"a" * 8192 + b"\tthree\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=ROOT / "build/cargo/release/openbridge-isa")
    parser.add_argument("--guests", type=Path, default=ROOT / "build/guests")
    options = parser.parse_args()
    count = 0

    def check(*args, data=b"", out=b"", err=b"", code=0):
        nonlocal count
        command = [str(options.runner.resolve()), "run", *map(str, args)]
        result = subprocess.run(command, input=data, capture_output=True, timeout=15)
        # Only the statistics counters and the fault PC vary with the build.
        err_ok = err.fullmatch(result.stderr) if isinstance(err, re.Pattern) else result.stderr == err
        if result.returncode != code or result.stdout != out or not err_ok:
            raise SystemExit(
                f"FAIL {command!r} with {len(data)} input bytes\n"
                f"expected exit {code}, stdout ({len(out)}) {out[:80]!r}, stderr {err!r}\n"
                f"got exit {result.returncode}, stdout ({len(result.stdout)}) "
                f"{result.stdout[:80]!r}, stderr {result.stderr[:512]!r}"
            )
        count += 1

    with tempfile.TemporaryDirectory() as tmp:
        renamed = Path(tmp) / "renamed program"
        for arch in ("x64", "arm64"):
            guest = options.guests / arch
            for args in ([], [""], ["", "a", ""], ["你好", "two words", "🌍"],
                         ["-n", "--stats", "--max-steps", "--"]):
                check(guest / "echo", *args, out=(" ".join(args) + "\n").encode())

            for data in inputs():
                # bytes.split uses the same six ASCII separators as the guest.
                counts = b"%d %d %d\n" % (data.count(b"\n"), len(data.split()), len(data))
                check(guest / "wc", data=data, out=counts)
                check(guest / "sum", data=data, out=b"%d\n" % sum(data))
                check(guest / "cat", data=data, out=data)
                check(guest / "upper", data=data, out=data.upper())
                check(guest / "lower", data=data, out=data.lower())
                check(guest / "tr", "a", "z", data=data, out=data.replace(b"a", b"z"))
            for args in ([], ["a"], ["a", ""], ["a", "abc"], ["你", "x"], ["a", "b", "c"]):
                check(guest / "tr", *args, code=2, err=b"expected two single bytes\n")
            for program in ("wc", "cat", "upper", "lower", "sum"):
                check(guest / program, "bad", code=2, err=b"expected stdin only\n")

            renamed.write_bytes((guest / "upper").read_bytes())
            stats = re.compile(
                b"openbridge-isa guest=" + arch.capitalize().encode()
                + rb" instructions=[1-9]\d* cache_hits=[1-9]\d* decoded_blocks=[1-9]\d*"
                rb" syscalls=[1-9]\d* mapped_bytes=[1-9]\d*\n"
            )
            data = b"abC\x00" * 2049
            check("--stats", "--", renamed, data=data, out=data.upper(), err=stats)
            check("--max-steps", "1", guest / "echo", code=125,
                  err=re.compile(rb"openbridge-isa: instruction limit 1 reached at 0x[0-9a-f]+\n"))

        renamed.write_bytes(b"\x7fELF")
        check(renamed, code=125, err=b"openbridge-isa: truncated ELF header\n")
        for value in ("0", "-1", "abc"):
            check("--max-steps", value, renamed, code=125, err=USAGE)
    print(f"PASS: {count} guest CLI checks (x64 and arm64)")


if __name__ == "__main__":
    main()
