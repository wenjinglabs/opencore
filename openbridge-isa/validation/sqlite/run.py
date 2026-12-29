#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Check the pinned :memory: SQLite engine guest through the OpenBridge CLI."""
import argparse
from pathlib import Path
import platform
import subprocess

ROOT = Path(__file__).resolve().parents[2]
TRANSACTION = (
    "CREATE TABLE t(v INTEGER);"
    "BEGIN;INSERT INTO t VALUES(12),(30);COMMIT;"
    "BEGIN;INSERT INTO t VALUES(99);ROLLBACK;"
    "SELECT count(*),sum(v) FROM t;SELECT v/-5 FROM t ORDER BY v;"
)
CASES = [
    ("SELECT sqlite_version(),1;", b"3.50.4|1\n", b"", 0),
    (TRANSACTION, b"2|42\n-2\n-6\n", b"", 0),
    ("SELECT * FROM absent;", b"", b"SQLite: no such table: absent\n", 1),
]


def verify(command, sql, output, error, status):
    result = subprocess.run(command + [sql], stdin=subprocess.DEVNULL,
                            capture_output=True, timeout=30)
    observed = result.returncode, result.stdout, result.stderr
    if observed != (status, output, error):
        raise SystemExit(f"FAIL {command!r}: expected {(status, output, error)!r}; got {observed!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=ROOT / "build/cargo/release/openbridge-isa")
    parser.add_argument("--guests", type=Path, default=ROOT / "build/sqlite")
    parser.add_argument("--native", action="store_true",
                        help="also compare the same trusted ELF directly on matching Linux")
    args = parser.parse_args()
    native = platform.machine().lower()
    if args.native and (platform.system() != "Linux" or native not in ("aarch64", "x86_64")):
        parser.error("--native needs a matching Linux AArch64 or x86-64 host")
    checks = native_checks = 0
    for arch in ("aarch64", "x86_64"):
        elf = str(args.guests.resolve() / (arch + "-query"))
        for sql, out, err, status in CASES:
            if args.native and native == arch:
                verify([elf], sql, out, err, status)
                native_checks += 1
            for mode in ([], ["--jit"], ["--auto"]):
                verify([str(args.runner.resolve()), "run", *mode, elf], sql, out, err, status)
                checks += 1
    print(f"PASS: {checks} SQLite engine CLI checks, {native_checks} native reference checks")


if __name__ == "__main__":
    main()
