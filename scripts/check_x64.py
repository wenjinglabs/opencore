#!/usr/bin/env python3
"""Exercise packaged SDL/input libraries and optional loopback transfers on Android x86_64."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
LIBS = ("libopencore_sdl.so", "libopencore_glfw.so", "libopencore_bridge.so")
CASES = ("sdl_clock", "input_burst", "display_rate")
WORKLOADS = (
    "serial", "parallel", "mixed", "assets", "bulk", "chunked", "single_stream", "segmented",
    "shared_stream", "shared_ranges", "variable_link", "adaptive_assets", "local_stream", "local_ranges",
    "small_uniform", "small_mixed",
)


def build_cases(archive: Path, out: Path) -> None:
    home = os.environ.get("ANDROID_NDK_HOME") or os.environ.get("ANDROID_NDK_ROOT")
    if not home:
        raise SystemExit("Set ANDROID_NDK_HOME to the Android NDK directory.")
    host = {"win32": "windows", "linux": "linux", "darwin": "darwin"}[sys.platform]
    clang = Path(home) / "toolchains/llvm/prebuilt" / f"{host}-x86_64" / "bin/clang"
    if sys.platform == "win32":
        clang = clang.with_suffix(".exe")
    prefix = "lib" if archive.suffix.lower() == ".apk" else "jni"
    with ZipFile(archive) as package:
        for lib in LIBS:
            (out / lib).write_bytes(package.read(f"{prefix}/x86_64/{lib}"))
    for case in CASES:
        subprocess.run([
            clang, "--target=x86_64-linux-android29", "-Wall", "-Wextra", "-Werror", "-O2",
            "-Wl,-z,max-page-size=16384", ROOT / f"native/tests/{case}.c",
            "-L" + str(out), "-lopencore_sdl", "-lopencore_glfw", "-lopencore_bridge", "-o", out / case,
        ], check=True)


def build_profile() -> Path:
    # Keep Cargo's artifact messages. Use the NDK driver explicitly because
    # cargo-ndk's linker proxy needs private state missing from ndk-env.
    root = ROOT / "rust"
    toolchain = json.loads(subprocess.check_output(
        ["cargo", "ndk-env", "-t", "x86_64", "-P", "29", "--json"], cwd=root,
    ))
    result = subprocess.run([
        "cargo", "rustc", "--target", "x86_64-linux-android", "--locked", "--release",
        "-p", "opencore-engine", "--test", "r1d_bench",
        "--message-format=json-render-diagnostics", "--",
        "-C", "linker=" + toolchain["CLANG_PATH"],
        "-C", "link-arg=--target=x86_64-linux-android29",
    ], cwd=root, env={**os.environ, **toolchain}, check=True, stdout=subprocess.PIPE)
    for line in result.stdout.splitlines():
        if not line.startswith(b"{"):
            continue
        item = json.loads(line)
        if (item.get("reason") == "compiler-artifact"
                and item["target"]["name"] == "r1d_bench" and item.get("executable")):
            return Path(item["executable"])
    raise SystemExit("Cargo did not report an r1d_bench executable.")


def summarize(logs: list[str]) -> None:
    for run, log in enumerate(logs, 1):
        for line in log.splitlines():
            if "[widths]" in line:
                print(f"run={run}", line[line.index("[widths]"):])
    for label in WORKLOADS:
        pattern = rf"\[transfer\] {label} .*?elapsed_ms=([\d.]+) peak_kib=([\d.]+) mib_s=([\d.]+) slots=(\d+) delayed_peak=(\d+)"
        rows = [re.search(pattern, log) for log in logs]
        if not all(rows):
            raise SystemExit(f"Missing {label} result.")
        medians = [statistics.median(float(row[i]) for row in rows) for i in (1, 2, 3)]
        concurrency = ""
        if label in ("serial", "parallel", "single_stream", "segmented", "shared_stream",
                     "shared_ranges", "variable_link", "adaptive_assets", "small_uniform", "small_mixed"):
            peaks = [int(row[5]) for row in rows]
            concurrency = f", peak pending {min(peaks)}..{max(peaks)} of {rows[0][4]} slots"
        print(f"{label} ({len(rows)} runs): {medians[0]:.2f} ms, "
              f"{medians[1]:.1f} KiB incremental heap, {medians[2]:.2f} MiB/s{concurrency}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="Path to a locally built AAR or APK")
    parser.add_argument("--serial", required=True, help="x86_64 emulator serial from adb devices")
    parser.add_argument("--transfer-runs", type=int, default=0, help="Include this many Rust benchmark runs")
    args = parser.parse_args()
    if args.transfer_runs < 0:
        parser.error("--transfer-runs must be nonnegative")

    def adb(*command: str) -> str:
        result = subprocess.run(
            ["adb", "-s", args.serial, *command], timeout=180, stdout=subprocess.PIPE,
        )
        text = result.stdout.decode("utf-8", "replace").strip()
        if result.returncode:
            raise SystemExit(text or f"adb {command[0]} failed with exit code {result.returncode}")
        return text

    if adb("shell", "getprop ro.product.cpu.abi") != "x86_64":
        raise SystemExit("Select an x86_64 Android emulator.")
    with TemporaryDirectory(prefix="opencore-x64-") as tmp:
        out = Path(tmp)
        build_cases(args.archive, out)
        files = {name: out / name for name in LIBS + CASES}
        if args.transfer_runs:
            files["transfer"] = build_profile()
        remote = adb("shell", "mktemp -d /data/local/tmp/opencore-x64.XXXXXXXX")
        if not re.fullmatch(r"/data/local/tmp/opencore-x64\.[a-zA-Z0-9]{8}", remote):
            raise SystemExit("Unexpected remote temporary directory.")
        try:
            for name, path in files.items():
                data = path.read_bytes()
                if not data.startswith(b"\x7fELF\x02\x01") or data[18:20] != b"\x3e\x00":
                    raise SystemExit(f"{name} is not an x86_64 ELF.")
                adb("push", str(path), f"{remote}/{name}")
                if adb("shell", f"sha256sum {remote}/{name}").split()[0] != hashlib.sha256(data).hexdigest():
                    raise SystemExit(f"Transfer check failed for {name}.")
            adb("shell", "chmod 700 " + " ".join(f"{remote}/{case}" for case in CASES))
            for case in CASES:
                print(case, adb("shell", f"cd {remote} && LD_LIBRARY_PATH={remote} ./{case}"))
            if args.transfer_runs:
                adb("shell", f"chmod 700 {remote}/transfer")
                logs = []
                for _ in range(args.transfer_runs):
                    result = adb("shell", f"cd {remote} && TMPDIR={remote} ./transfer "
                                 "profile_transfer_workloads --ignored --nocapture --test-threads=1 2>&1")
                    if "test result: ok. 1 passed" not in result:
                        raise SystemExit(result)
                    logs.append(result)
                summarize(logs)
                repair = adb("shell", f"cd {remote} && TMPDIR={remote} ./transfer "
                             "profile_repair_plan --ignored --nocapture --test-threads=1 2>&1")
                if "test result: ok. 1 passed" not in repair:
                    raise SystemExit(repair)
                for line in repair.splitlines():
                    if "[repair]" in line:
                        print(line[line.index("[repair]"):])
        finally:
            for name in files:
                adb("shell", f"rm -f {remote}/{name}")
            adb("shell", f"rmdir {remote}")


if __name__ == "__main__":
    main()
