#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Build SQLite 3.50.4 in-memory engine fixtures from a local official ZIP.

Input: https://sqlite.org/2025/sqlite-amalgamation-3500400.zip
No download is performed, and no upstream source is written outside build/.
"""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[2]
ARCHIVE_SHA256 = "1d3049dd0f830a025a53105fc79fd2ab9431aea99e137809d064d8ee8356b032"
# Published at https://sqlite.org/releaselog/3_50_4.html
SOURCE_SHA3 = "9145255e83da6529e70121ee4d7a4c88fe83ca4511da0c9ed13d10842df36782"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--with-floating-point", action="store_true",
                        help="build exploratory FP-enabled guests separately in build/sqlite-fp")
    args = parser.parse_args()
    zig = os.environ.get("ZIG", "zig")
    if subprocess.check_output([zig, "version"], text=True).strip() != "0.14.1":
        parser.error("expected Zig 0.14.1")
    out = ROOT / "build" / ("sqlite-fp" if args.with_floating_point else "sqlite")
    out.mkdir(parents=True, exist_ok=True)
    with args.archive.open("rb") as source:
        digest = hashlib.sha256()
        for chunk in iter(lambda: source.read(65536), b""):
            digest.update(chunk)
        if digest.hexdigest() != ARCHIVE_SHA256:
            parser.error("expected official SQLite amalgamation 3.50.4 ZIP")
        with zipfile.ZipFile(source) as archive, tempfile.TemporaryDirectory(dir=out) as stage:
            src = Path(stage)
            for name in ("sqlite3.h", "sqlite3.c"):
                content = archive.read("sqlite-amalgamation-3500400/" + name)
                if name.endswith(".c") and hashlib.sha3_256(content).hexdigest() != SOURCE_SHA3:
                    parser.error("sqlite3.c does not match the SQLite release")
                (src / name).write_bytes(content)
            for arch in ("aarch64", "x86_64"):
                subprocess.run([
                    zig, "cc", "-target", arch + "-linux-musl", "-mcpu=baseline", "-Oz",
                    "-g0", "-fno-pie", "-fno-vectorize", "-fno-slp-vectorize",
                    "-fno-stack-protector", "-static", "-no-pie", "-s",
                    "-DSQLITE_OMIT_LOAD_EXTENSION", "-DSQLITE_THREADSAFE=0",
                    "-DSQLITE_TEMP_STORE=3",
                    *([] if args.with_floating_point else ["-DSQLITE_OMIT_FLOATING_POINT"]),
                    "-I", str(src),
                    str(ROOT / "validation/sqlite/query.c"), str(src / "sqlite3.c"),
                    "-o", str(src / (arch + "-query")),
                ], check=True)
            # Do not mix new and old builds if the second compile fails.
            for arch in ("aarch64", "x86_64"):
                name = arch + "-query"
                (src / name).replace(out / name)


if __name__ == "__main__":
    main()
