#!/usr/bin/env python3
"""Build isolated host binaries and compare the real JNI input queue (not game FPS)."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = "native/input_bridge.c"
HEADER = "native/opencore_bridge.h"
HARNESS = ROOT / "native/tests/input_queue_host.c"
FLAGS = ["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-pthread"]
# Fixed-size, alternating event kinds: no incidental coalescing in either version.
WORKLOADS = {
    "empty": ("drain", 0, 4096),
    "one": ("drain", 1, 4096),
    "four": ("drain", 4, 4096),
    "sixteen": ("drain", 16, 4096),
    "thirty_two": ("drain", 32, 2048),
    "sixty_four": ("drain", 64, 2048),
    "wrap_sixty_four": ("wrap", 64, 256),
    "roundtrip_four": ("roundtrip", 4, 4096),
    "roundtrip_sixty_four": ("roundtrip", 64, 2048),
    "aggregate_empty": ("aggregate", 0, 16384),
    "aggregate_one": ("aggregate", 1, 16384),
    "aggregate_four": ("aggregate", 4, 8192),
    "aggregate_sixteen": ("aggregate", 16, 4096),
    "aggregate_thirty_two": ("aggregate", 32, 4096),
    "aggregate_sixty_four": ("aggregate", 64, 2048),
    "aggregate_roundtrip_four": ("aggregate_roundtrip", 4, 8192),
    "aggregate_roundtrip_sixty_four": ("aggregate_roundtrip", 64, 2048),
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


def build_binaries(paths, harness, compiler, jni):
    executables = {}
    for label, source in paths.items():
        binary = source / "input_queue_host"
        subprocess.run(
            [compiler, *FLAGS, "-I" + str(jni), "-I" + str(jni / "linux"), "-I" + str(source),
             str(harness), str(source / Path(SOURCE).name), "-o", str(binary)],
            check=True,
        )
        executables[label] = binary
    return executables


def run_one(binary, mode, batch, reps, cpu):
    command = ["taskset", "-c", str(cpu), str(binary), "bench", mode, str(batch), str(reps)]
    proc = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    output = proc.stdout.read()
    proc.stdout.close()
    _, status, usage = os.wait4(proc.pid, 0)
    proc.returncode = os.waitstatus_to_exitcode(status)
    if proc.returncode or f"mode={mode} batch={batch} groups=15 reps={reps} errors=0" not in output:
        raise RuntimeError(f"benchmark did not complete ({proc.returncode}): {output}")
    sample_pairs = re.findall(r"sample=(\d+) ns_per_batch=([\d.]+)", output)
    samples = [float(value) for _, value in sample_pairs]
    if [int(index) for index, _ in sample_pairs] != list(range(15)):
        raise RuntimeError(f"missing/duplicate samples: {output}")
    timer_pair = float(re.search(r"timer_pair_ns=([\d.]+)", output).group(1))
    ordered = sorted(samples)
    return {
        "group_mean_ns": samples,
        "median_ns": statistics.median(samples),
        "p90_group_mean_ns": ordered[math.ceil(0.9 * len(samples)) - 1],
        "timer_pair_ns": timer_pair,
        "process_cpu_seconds": usage.ru_utime + usage.ru_stime,
        "process_peak_rss_kib": usage.ru_maxrss,
    }


def compare(binaries, workload, cpu, pairs):
    mode, batch, reps = WORKLOADS[workload]
    rows = {label: [] for label in binaries}
    for pair in range(pairs):
        order = ("baseline", "candidate") if pair % 2 == 0 else ("candidate", "baseline")
        for label in order:
            row = run_one(binaries[label], mode, batch, reps, cpu)
            rows[label].append(row)
            print(workload, label, pair, f"median={row['median_ns']:.3f}ns p90={row['p90_group_mean_ns']:.3f}ns", flush=True)
    metrics = ("median_ns", "p90_group_mean_ns", "timer_pair_ns", "process_cpu_seconds", "process_peak_rss_kib")
    medians = {
        label: {metric: statistics.median(s[metric] for s in samples) for metric in metrics}
        for label, samples in rows.items()
    }
    old, new = (medians[label]["median_ns"] for label in ("baseline", "candidate"))
    return {
        "workload": workload, "mode": mode, "events_per_batch": batch,
        "pairs": pairs, "groups_per_process": 15, "batches_per_group": reps,
        "timed_batches": 2 * pairs * 15 * reps,
        "samples": rows, "medians": medians,
        "candidate_faster_pairs": sum(b["median_ns"] < a["median_ns"]
                                      for a, b in zip(rows["baseline"], rows["candidate"])),
        "median_reduction_percent": 100 * (old - new) / old,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, help="Git commit of baseline input bridge")
    parser.add_argument("--jni-include", required=True, type=Path, help="JDK include path containing jni.h and linux/jni_md.h")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--compiler", default="cc")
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
            parser.error(f"missing official JDK header: {header}")
    args.output = args.output.resolve()
    base = git("rev-parse", f"{args.baseline}^{{commit}}").decode().strip()
    # Same harness bytes and flags, private baseline/candidate build locations.
    with tempfile.TemporaryDirectory(prefix="input-queue-ab-", dir=args.output.parent) as tmp:
        out = Path(tmp)
        harness = out / HARNESS.name
        harness.write_bytes(HARNESS.read_bytes())
        paths = materialize(base, out)
        source_hash = {label: digest(source / Path(SOURCE).name) for label, source in paths.items()}
        header_hash = {label: digest(source / Path(HEADER).name) for label, source in paths.items()}
        if source_hash["baseline"] == source_hash["candidate"]:
            parser.error("sources identical; supply a distinct candidate")
        binaries = build_binaries(paths, harness, args.compiler, jni)
        hashes = {label: digest(binary) for label, binary in binaries.items()}
        if hashes["baseline"] == hashes["candidate"]:
            parser.error("executables identical; cannot compare")
        correctness = {}
        for label, binary in binaries.items():
            correctness[label] = subprocess.check_output([str(binary)], text=True, timeout=30).strip()
        report = {
            "scope": "Synthetic queue-only Linux x86_64 host microbenchmark. Real public opencore_input_drain and JNI producer C functions (no JVM/Android runtime/game). Mixed noncoalescing events, exact FIFO checks outside timing. Drain-only excludes producer and verify; roundtrip times producer+drain. Wrap always spans end (19 events then 45), preparation excluded. Drain-only, wrap and roundtrip include two CLOCK_MONOTONIC readings per call; timer pair cost reported, not subtracted. Aggregate times repeated empty calls or drains a prefilled 2048-event ring to disjoint output ranges with one clock pair per full sweep, verifies afterwards, reports ns/drain; confirms timer-sensitive microbenchmarks but models sustained backlog rather than low normal queue occupancy. Aggregate roundtrip fills each small batch immediately before its drain (not a full queued backlog), one clock pair per 2048-event sweep, validates the whole sequence after timing. Three excluded warmup groups; median of 15 group means, p90 nearest rank of group means (not per-event p90), then median across alternating process pairs. wait4 whole-process CPU/RSS includes setup, warmup, validation and wrap preparation; RSS includes inherited parent floor. No device latency/FPS inference.",
            "baseline_commit": base, "candidate_head": git("rev-parse", "HEAD").decode().strip(),
            "compiler": subprocess.check_output([args.compiler, "--version"], text=True).splitlines()[0],
            "host": os.uname().sysname + " " + os.uname().machine,
            "flags": FLAGS, "source_sha256": source_hash, "bridge_header_sha256": header_hash,
            "harness_sha256": digest(harness),
            "jni_header_sha256": {key: digest(jni / key) for key in ("jni.h", "linux/jni_md.h")},
            "binary_sha256": hashes, "cpu_affinity": [cpu], "correctness": correctness,
            "runs": [],
        }
        for workload in args.workloads:
            report["runs"].append(compare(binaries, workload, cpu, args.pairs))
            args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps([{k: v for k, v in row.items() if k != "samples"}
                      for row in report["runs"]], indent=2))


if __name__ == "__main__":
    main()
