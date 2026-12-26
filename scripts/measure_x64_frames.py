#!/usr/bin/env python3
"""Sample an Android x86_64 game's presented frames. No app changes or trace resets."""

from __future__ import annotations

import argparse
import json
import math
import re
import shlex
import subprocess


def summarize(output: str) -> dict:
    # The middle column is actual present time. Fence timestamps may still
    # be pending. Intersect neighboring windows before merging their history.
    history = set()
    previous = set()
    periods = set()
    start = None
    blocks = output.replace("\r", "").split("FRAME_WINDOW\n")[1:]
    for number, block in enumerate(blocks, 1):
        rows = block.strip().splitlines()
        if not rows or not rows[0].isdigit() or int(rows[0]) <= 0:
            raise ValueError(f"No refresh period at sample {number}")
        periods.add(int(rows[0]))
        points = {
            int(row[1]) for row in (line.split() for line in rows[1:])
            if len(row) == 3 and row[1].isdigit() and 0 < int(row[1]) < 2**62
        }
        if not points:
            raise ValueError(f"No presented frames at sample {number}")
        if previous and not previous.intersection(points):
            raise ValueError(f"Frame history gap at sample {number}. Repeat the measurement.")
        if start is None:
            start = max(points)
        history.update(points)
        previous = points

    if start is None:
        raise ValueError("No frame samples.")
    times = sorted(t for t in history if t >= start)
    if len(times) < 2:
        raise ValueError("No new frames. Keep the game in the foreground.")
    deltas = sorted((b - a) / 1e6 for a, b in zip(times, times[1:]))
    elapsed = (times[-1] - times[0]) / 1e9
    # Average the durations in the slowest 1% before converting back to FPS.
    slowest = deltas[-math.ceil(len(deltas) / 100):]
    return {
        "refresh_hz": sorted(round(1e9 / ns, 2) for ns in periods),
        "windows": len(blocks),
        "frames": len(deltas),
        "seconds": round(elapsed, 3),
        "presented_fps": round(len(deltas) / elapsed, 2),
        "p95_ms": round(deltas[math.ceil(.95 * len(deltas)) - 1], 3),
        "p99_ms": round(deltas[math.ceil(.99 * len(deltas)) - 1], 3),
        "one_percent_low_fps": round(1000 * len(slowest) / sum(slowest), 2),
        "max_ms": round(deltas[-1], 3),
        "over_25_ms": sum(dt > 25 for dt in deltas),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--package", required=True, help="Game application ID")
    parser.add_argument("--seconds", type=int, default=10, choices=range(1, 121), metavar="1..120")
    args = parser.parse_args()

    def shell(command: str) -> str:
        data = subprocess.check_output(
            ["adb", "-s", args.serial, "shell", command], timeout=args.seconds * 2 + 20,
        )
        return data.decode("utf-8", "replace").strip()

    if shell("getprop ro.product.cpu.abi") != "x86_64":
        parser.error("Select an Android x86_64 emulator.")
    if not re.fullmatch(r"[A-Za-z0-9_.]+", args.package):
        parser.error("Invalid application ID.")
    layers = [
        name for name in shell("dumpsys SurfaceFlinger --list").splitlines()
        if name.startswith("SurfaceView[" + args.package + "/") and "(BLAST)" in name
    ]
    if len(layers) != 1:
        parser.error(f"Expected one active BLAST game SurfaceView. Found {len(layers)}.")
    # Keep data collection on device. A 250 ms interval leaves overlap
    # in Android's 128-entry history even on a 240 Hz display.
    layer = shlex.quote(layers[0])
    count = args.seconds * 4 + 1
    result = shell(
        f"i=0; while [ $i -lt {count} ]; do echo FRAME_WINDOW; "
        f"dumpsys SurfaceFlinger --latency {layer}; i=$((i+1)); sleep 0.25; done"
    )
    try:
        stats = summarize(result)
    except ValueError as error:
        parser.error(str(error))
    if stats["windows"] != count:
        parser.error("Incomplete frame capture.")
    print(json.dumps(stats, indent=2))


if __name__ == "__main__":
    main()
