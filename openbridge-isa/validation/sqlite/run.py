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
REAL_TABLE = (
    "CREATE TABLE f(v REAL);"
    "INSERT INTO f VALUES(1.25),(2.5),(-0.75);"
)
CASES = [
    ("SELECT sqlite_version(),1;", b"3.50.4|1\n", b"", 0),
    (TRANSACTION, b"2|42\n-2\n-6\n", b"", 0),
    ("SELECT * FROM absent;", b"", b"SQLite: no such table: absent\n", 1),
]
FLOAT_CASES = [
    ("SELECT typeof(1.25),1.25+0.5,5.0/0.0 IS NULL;",
     b"real|1.75|1\n", b"", 0),
    ("SELECT CAST(1e30 AS INTEGER),CAST(-1e30 AS INTEGER),(-0.0)=0.0,((1e300*1e300)*0.0) IS NULL;",
     b"9223372036854775807|-9223372036854775808|1|1\n", b"", 0),
    (REAL_TABLE + "SELECT count(*),sum(v),avg(v),min(v),max(v) FROM f;",
     b"3|3.0|1.0|-0.75|2.5\n", b"", 0),
    (REAL_TABLE + "SELECT v,v*2,v/2,CAST(v AS INTEGER),v<0,v>=1.5 FROM f ORDER BY v;",
     b"-0.75|-1.5|-0.375|0|1|0\n1.25|2.5|0.625|1|0|0\n2.5|5.0|1.25|2|0|1\n", b"", 0),
]


def verify(command, sql, output, error, status):
    result = subprocess.run(command + [sql], stdin=subprocess.DEVNULL,
                            capture_output=True, timeout=30)
    observed = result.returncode, result.stdout, result.stderr
    if observed != (status, output, error):
        raise SystemExit(f"FAIL {command!r} SQL {sql!r}: expected {(status, output, error)!r}; got {observed!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=ROOT / "build/cargo/release/openbridge-isa")
    parser.add_argument("--guests", type=Path,
                        help="directory of guest ELFs (defaults to build/sqlite or build/sqlite-fp)")
    parser.add_argument("--with-floating-point", action="store_true",
                        help="test the FP-enabled build, including REAL SQL behavior")
    parser.add_argument("--native", action="store_true",
                        help="also compare the same trusted ELF directly on matching Linux")
    args = parser.parse_args()
    guests = args.guests or ROOT / "build" / ("sqlite-fp" if args.with_floating_point else "sqlite")
    cases = CASES + FLOAT_CASES if args.with_floating_point else CASES
    native = platform.machine().lower()
    if args.native and (platform.system() != "Linux" or native not in ("aarch64", "x86_64")):
        parser.error("--native needs a matching Linux AArch64 or x86-64 host")
    checks = native_checks = 0
    if args.native:
        elf = str(guests.resolve() / (native + "-query"))
        for sql, out, err, status in cases:
            verify([elf], sql, out, err, status)
            native_checks += 1
    for arch in ("aarch64", "x86_64"):
        elf = str(guests.resolve() / (arch + "-query"))
        for sql, out, err, status in cases:
            for mode in ([], ["--jit"], ["--auto"]):
                verify([str(args.runner.resolve()), "run", *mode, elf], sql, out, err, status)
                checks += 1
    print(f"PASS: {checks} SQLite engine CLI checks, {native_checks} native reference checks")


if __name__ == "__main__":
    main()
