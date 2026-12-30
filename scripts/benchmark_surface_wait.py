#!/usr/bin/env python3
"""Independent Linux host A/B of the real surface generation wait bridge."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = "native/surface_bridge.c"
HEADER = "native/opencore_bridge.h"
HARNESS = ROOT / "native/tests/surface_wait_host.c"
STUBS = ROOT / "native/tests/host_surface_stubs"
FLAGS = [
    "-D_GNU_SOURCE", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror",
    # GCC warns in unchanged nativeTuneRenderThread directory-name formatting.
    "-Wno-format-truncation", "-pthread", "-ffunction-sections", "-fdata-sections",
    "-Wl,--gc-sections",
]
WORKLOADS = {
    "stable100": 1_000_000,
    "stable0": 1_000_000,
    "detached0": 1_000_000,
    "acquire_release": 200_000,
    "reattach": 100_000,
    "attach_detach": 100_000,
}


def digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def materialize(base, out):
    paths = {}
    for label in ("baseline", "candidate"):
        location = out / label
        location.mkdir()
        for filename in (SOURCE, HEADER):
            data = git("show", f"{base}:{filename}") if label == "baseline" else (ROOT / filename).read_bytes()
            (location / Path(filename).name).write_bytes(data)
        paths[label] = location
    return paths


def build_binaries(paths, harness, stubs, compiler, jni):
    executables = {}
    for label, source in paths.items():
        binary = source / "surface_wait_host"
        subprocess.run([
            compiler, *FLAGS, "-include", str(stubs / "pthread_compat.h"),
            "-I" + str(stubs), "-I" + str(jni), "-I" + str(jni / "linux"),
            "-I" + str(source), str(harness), str(stubs / "platform.c"),
            str(source / Path(SOURCE).name), "-o", str(binary),
        ], check=True)
        executables[label] = binary
    return executables


def run_one(binary, mode, reps, cpu):
    command = ["taskset", "-c", str(cpu), str(binary), "bench", mode, str(reps)]
    proc = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    output = proc.stdout.read()
    proc.stdout.close()
    _, status, usage = os.wait4(proc.pid, 0)
    proc.returncode = os.waitstatus_to_exitcode(status)
    if proc.returncode or f"mode={mode} groups=15 reps={reps} errors=0" not in output:
        raise RuntimeError(f"benchmark did not complete ({proc.returncode}): {output}")
    samples = re.findall(r"sample=(\d+) ns_per_cycle=([\d.]+)", output)
    if [int(index) for index, _ in samples] != list(range(15)):
        raise RuntimeError(f"missing/duplicate samples: {output}")
    means = [float(value) for _, value in samples]
    ordered = sorted(means)
    return {
        "group_mean_ns": means,
        "median_ns": statistics.median(means),
        "p90_group_mean_ns": ordered[math.ceil(0.9 * len(means)) - 1],
        "process_cpu_seconds": usage.ru_utime + usage.ru_stime,
        "process_peak_rss_kib": usage.ru_maxrss,
    }


def compare(binaries, workload, cpu, pairs):
    reps = WORKLOADS[workload]
    rows = {label: [] for label in binaries}
    for pair in range(pairs):
        order = ("baseline", "candidate") if pair % 2 == 0 else ("candidate", "baseline")
        for label in order:
            row = run_one(binaries[label], workload, reps, cpu)
            rows[label].append(row)
            print(workload, label, pair, f"median={row['median_ns']:.3f}ns p90={row['p90_group_mean_ns']:.3f}ns", flush=True)
    metrics = ("median_ns", "p90_group_mean_ns", "process_cpu_seconds", "process_peak_rss_kib")
    medians = {
        label: {metric: statistics.median(s[metric] for s in samples) for metric in metrics}
        for label, samples in rows.items()
    }
    old, new = (medians[label]["median_ns"] for label in ("baseline", "candidate"))
    return {
        "workload": workload, "pairs": pairs, "groups_per_process": 15, "cycles_per_group": reps,
        "timed_cycles": 2 * pairs * 15 * reps,
        "samples": rows, "medians": medians,
        "candidate_faster_pairs": sum(b["median_ns"] < a["median_ns"]
                                      for a, b in zip(rows["baseline"], rows["candidate"])),
        "median_reduction_percent": 100 * (old - new) / old,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True)
    parser.add_argument("--jni-include", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--compiler", default="gcc", help="GCC-compatible host C compiler")
    parser.add_argument("--pairs", type=int, default=7)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--workloads", nargs="+", choices=list(WORKLOADS), default=list(WORKLOADS))
    args = parser.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    cpu = cpus[0] if args.cpu is None else args.cpu
    if args.pairs < 3 or cpu not in cpus:
        parser.error("use >=3 alternating pairs and an available CPU")
    jni = args.jni_include.resolve()
    for header in (jni / "jni.h", jni / "linux" / "jni_md.h"):
        if not header.is_file():
            parser.error(f"missing JDK header: {header}")
    args.output = args.output.resolve()
    base = git("rev-parse", f"{args.baseline}^{{commit}}").decode().strip()
    with tempfile.TemporaryDirectory(prefix="surface-wait-ab-", dir=args.output.parent) as tmp:
        out = Path(tmp)
        harness = out / HARNESS.name
        harness.write_bytes(HARNESS.read_bytes())
        stubs = out / STUBS.name
        shutil.copytree(STUBS, stubs)
        paths = materialize(base, out)
        source_hash = {label: digest(source / Path(SOURCE).name) for label, source in paths.items()}
        header_hash = {label: digest(source / Path(HEADER).name) for label, source in paths.items()}
        if source_hash["baseline"] == source_hash["candidate"]:
            parser.error("sources identical; supply a distinct candidate")
        binaries = build_binaries(paths, harness, stubs, args.compiler, jni)
        hashes = {label: digest(binary) for label, binary in binaries.items()}
        if hashes["baseline"] == hashes["candidate"]:
            parser.error("executables identical; cannot compare")
        correctness = {
            label: subprocess.check_output([str(binary)], text=True, timeout=30).strip()
            for label, binary in binaries.items()
        }
        report = {
            "scope": "Linux x86_64 host-only microbenchmark of the actual opencore_surface_wait implementation, called once per main EGL swap in production. Actual pthread mutex/condition and candidate atomic generation. Android ANativeWindow/log replaced by explicit host stand-ins (atomic reference counter only); Android monotonic condition adapted to glibc pthread_cond_clockwait(CLOCK_MONOTONIC). No JVM/Android/EGL/driver/device frame. Stable100 matches main render timeout, stable0 nonblocking, detached0 nonblocking control, acquire_release locked reference/dims control, reattach fake same-window size update+generation wait, attach_detach fake native window attach+stable wait+detach+nonblocking wait. Detached positive wait correctness tested, not timed as throughput. Clock pair once per 100k-1M cycles, returned generation checksums verified outside timed blocks. Three excluded warmup groups, 15 timed group means, median and nearest-rank p90 of group means then median across alternating process pairs. CPU/RSS via wait4 whole child incl warmup/setup/checks; RSS includes inherited Python floor. Host timing not Android performance or FPS.",
            "baseline_commit": base, "candidate_head": git("rev-parse", "HEAD").decode().strip(),
            "compiler": subprocess.check_output([args.compiler, "--version"], text=True).splitlines()[0],
            "host": os.uname().sysname + " " + os.uname().machine,
            "flags": FLAGS, "source_sha256": source_hash, "bridge_header_sha256": header_hash,
            "harness_sha256": digest(harness),
            "host_stub_sha256": {str(path.relative_to(stubs)): digest(path) for path in sorted(stubs.rglob("*")) if path.is_file()},
            "jni_header_sha256": {key: digest(jni / key) for key in ("jni.h", "linux/jni_md.h")},
            "binary_sha256": hashes, "cpu_affinity": [cpu], "correctness": correctness, "runs": [],
        }
        for workload in args.workloads:
            report["runs"].append(compare(binaries, workload, cpu, args.pairs))
            args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps([{k: v for k, v in row.items() if k != "samples"}
                      for row in report["runs"]], indent=2))


if __name__ == "__main__":
    main()
