#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Benchmark the x64 and arm64 Linux guests on macOS or Linux (Python 3.9+)."""

import argparse
import os
from pathlib import Path
import re
from statistics import median
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]


def measure(runner, guest, source, expected, mode):
    command = [runner, "run", "--stats", str(guest)]
    if guest.name == "tr":
        command += ["o", "x"]
    if mode in ("jit", "aot"):
        command.insert(2, "--" + mode)
    source.seek(0)
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        actions = [(os.POSIX_SPAWN_DUP2, stream.fileno(), fd)
                   for fd, stream in enumerate((source, out, err))]
        start = time.perf_counter()
        pid = os.posix_spawn(runner, command, os.environ, file_actions=actions)
        _, status, usage = os.wait4(pid, 0)
        elapsed_ms = (time.perf_counter() - start) * 1000

        # Every run, including the baseline and warm-up, must pass the same oracle.
        err.seek(0)
        stats = err.read(512)
        label = f"{runner} running {guest}"
        if status:
            raise SystemExit(f"{label} exited {os.waitstatus_to_exitcode(status)}: {stats!r}")
        out.seek(0)
        if out.read(len(expected) + 1) != expected:
            raise SystemExit(f"{label}: incorrect stdout (expected {len(expected)} bytes)")
        match = re.match(rb"openbridge-isa guest=(\w+) instructions=([1-9]\d*)\b", stats)
        if not match or match[1] != guest.parent.name.capitalize().encode():
            raise SystemExit(f"{label}: invalid --stats output: {stats!r}")
        if mode in ("jit", "aot") and guest.name in ("sum", "wc", "upper", "lower", "tr", "cksum"):
            if not re.search(rb"native_instructions=[1-9]\d*", stats) or (mode + "_loops=1").encode() not in stats:
                raise SystemExit(f"{label}: expected {mode} execution, got {stats!r}")
        rss_kib = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
        return elapsed_ms, rss_kib, int(match[2])


def benchmark(runners, runs, guest, source, expected):
    samples = {name: [] for name in runners}
    instructions = None
    for i in range(runs + 1):
        # Give each mode the same opportunity to run first.
        names = list(runners)
        offset = i % len(names)
        for name in names[offset:] + names[:offset]:
            ms, rss, count = measure(runners[name], guest, source, expected, name)
            if instructions is None:
                instructions = count
            elif count != instructions:
                raise SystemExit(
                    f"{name} running {guest}: {count} instructions, expected {instructions}"
                )
            if i:
                samples[name].append((ms, rss))

    row = f"{guest.parent.name + '/' + guest.name:<17} {instructions:>12}"
    medians = {}
    for name, values in samples.items():
        times, peaks = zip(*values)
        medians[name] = median(times)
        row += f" {medians[name]:11.3f} {max(peaks):9}"
    if "baseline" in runners and "jit" not in runners:
        row += f" {medians['baseline'] / medians['runner']:7.2f}x"
    print(row, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runner", type=Path, default=ROOT / "build/cargo/release/openbridge-isa")
    parser.add_argument("--baseline", type=Path, help="compare against this runner binary")
    parser.add_argument("--guests", type=Path, default=ROOT / "build/guests")
    parser.add_argument("--native", action="store_true",
                        help="also measure JIT and AOT, requires a runner linked by guests/aot.sh")
    parser.add_argument("--sbase", type=Path,
                        help="include sbase cksum from DIR (link it before using --native)")
    parser.add_argument("--large-image", action="store_true",
                        help="include the 12 MiB read-only data fixture")
    parser.add_argument("--runs", type=int, default=9, help="measured runs per binary (default 9)")
    options = parser.parse_args()
    if options.runs < 1:
        parser.error("--runs must be positive")

    runners = {}
    if options.baseline:
        runners["baseline"] = str(options.baseline.resolve())
    runners["runner"] = str(options.runner.resolve())
    if options.native:
        runners.update(jit=runners["runner"], aot=runners["runner"])
    print(f"1 MiB input, 1 warm-up, n={options.runs}, median wall time and peak RSS")
    header = "guest             instructions"
    for name in runners:
        header += f" {name + ' ms':>11}   RSS KiB"
    print(header + ("  speedup" if options.baseline and not options.native else ""))
    data = b"one two\n" * 131072
    cases = {"wc": b"131072 262144 1048576\n", "upper": data.upper(), "cat": data}
    if options.native:
        cases["lower"] = data.lower()
        cases["tr"] = data.replace(b"o", b"x")
        cases["sum"] = b"%d\n" % sum(data)
    guests = options.guests.resolve()
    with tempfile.TemporaryFile() as source:
        source.write(data)
        for arch in ("x64", "arm64"):
            for program, expected in cases.items():
                guest = guests / arch / program
                benchmark(runners, options.runs, guest, source, expected)
            if options.sbase:
                benchmark(runners, options.runs, options.sbase.resolve() / arch / "cksum",
                          source, b"2938091772 1048576\n")
            if options.large_image:
                image = guests / arch / "large-image"
                if not image.is_file() or image.stat().st_size < 12 * 1024 * 1024:
                    raise SystemExit("Build the fixture with bash guests/build.sh --large-image")
                benchmark(runners, options.runs, image, source, b"AZ")


if __name__ == "__main__":
    try:
        main()
    except OSError as error:
        raise SystemExit(str(error))
