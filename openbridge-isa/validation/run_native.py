#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Compare execution engines, including budget cuts inside native loops."""

import argparse
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
NATIVE = re.compile(
    rb"openbridge-isa jit_loops=(\d+) aot_loops=(\d+) native_instructions=(\d+) declined=(\d+)\n"
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=ROOT / "build/aot/openbridge-isa")
    parser.add_argument("--guests", type=Path, default=ROOT / "build/guests")
    parser.add_argument("--jit-only", action="store_true", help="runner without linked kernels")
    args = parser.parse_args()
    modes = ("--jit", "--auto") if args.jit_only else ("--jit", "--aot", "--auto")
    checks = hits = 0

    def verify(guest, data, budget=None):
        nonlocal checks, hits
        # Regular files give all processes the same read boundaries.
        with tempfile.TemporaryFile() as source:
            source.write(data)

            def execute(mode):
                source.seek(0)
                cmd = [str(args.runner.resolve()), "run", "--stats"]
                if budget is not None:
                    cmd.extend(["--max-steps", str(budget)])
                if mode:
                    cmd.append(mode)
                cmd.append(str(guest))
                if guest.name == "tr":
                    cmd.extend(["a", "z"])
                return subprocess.run(cmd, stdin=source,
                                      capture_output=True, timeout=10)

            ref = execute(None)
            if ref.returncode != (125 if budget else 0):
                raise SystemExit(f"interpreter failure {guest}: {ref.stderr!r}")
            for mode in modes:
                got = execute(mode)
                label = f"{mode} {guest} bytes={len(data)} budget={budget}"
                match = NATIVE.search(got.stderr)
                if (not match or ref.returncode != got.returncode or ref.stdout != got.stdout
                        or ref.stderr != NATIVE.sub(b"", got.stderr)):
                    raise SystemExit(f"{label}: interpreter mismatch: {got.stderr!r}")
                jit, aot, steps, declined = map(int, match.groups())
                if guest.name in ("wc", "sum", "upper", "lower", "tr") and len(data) >= 256 and budget is None:
                    expect_jit = mode == "--jit" or args.jit_only
                    if (jit, aot) != (expect_jit, not expect_jit) or not steps or declined:
                        raise SystemExit(f"{label}: native path missing: {got.stderr!r}")
                    hits += 1
                elif guest.name in ("cat", "echo") and steps:
                    raise SystemExit(f"{label}: expected interpreter fallback")
                checks += 1

    pattern = bytes(range(256)) * 257
    for arch in ("arm64", "x64"):
        guest = args.guests / arch
        for name in ("wc", "sum", "upper", "lower", "tr"):
            for size in (0, 1, 15, 16, 17, 18, 256, 4095, 4096, 4097, 65537):
                verify(guest / name, pattern[:size])
            for limit in (1, 99, 317, 399, 400, 401, 4095, 4096, 4097, 12001):
                verify(guest / name, pattern[:4097], limit)
        for name in ("cat", "echo"):
            verify(guest / name, pattern[:4097])
    print(f"PASS: {checks} engine comparisons, {hits} verified long native runs")


if __name__ == "__main__":
    main()
