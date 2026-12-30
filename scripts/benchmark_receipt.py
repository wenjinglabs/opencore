#!/usr/bin/env python3
"""Compare separately compiled Rust launch-preflight test executables on Linux."""
import argparse
import hashlib
import json
import os
import re
import statistics
import subprocess
from pathlib import Path

PATTERN = re.compile(
    r"RECEIPT_BENCH name=(\w+) files=(\d+) bytes=(\d+) cpus=(\d+) reps=(\d+) "
    r"first_ms=([\d.]+) median_ms=([\d.]+) p90_ms=([\d.]+) "
    r"min_ms=([\d.]+) max_ms=([\d.]+)"
)


def sample(binary, workload, affinity):
    command = [
        str(binary.resolve()), "managed_receipt_launch_benchmark",
        "--ignored", "--nocapture", "--test-threads=1",
    ]
    if affinity is not None:
        command = ["taskset", "-c", ",".join(map(str, affinity)), *command]
    env = dict(os.environ, OPENCORE_RECEIPT_BENCH=workload)
    # Reading stdout then wait4 preserves this independent child's Linux peak
    # RSS and CPU usage (including setup), not the Python process's.
    process = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    output = process.stdout.read()
    process.stdout.close()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    match = PATTERN.search(output)
    if process.returncode or not match:
        raise RuntimeError(f"{binary} failed ({process.returncode}):\n{output}")
    fields = match.groups()
    if fields[0] != workload:
        raise RuntimeError(f"unexpected workload: {fields[0]}")
    row = dict(zip(("files", "bytes", "available_cpus", "reps"), map(int, fields[1:5])))
    row.update(zip(("first_ms", "median_ms", "p90_ms", "min_ms", "max_ms"), map(float, fields[5:])))
    row.update(process_peak_rss_kib=usage.ru_maxrss, process_cpu_seconds=usage.ru_utime + usage.ru_stime)
    return row


def compare(binaries, workload, affinity, pairs):
    rows = {"baseline": [], "candidate": []}
    for i in range(pairs):
        order = ("baseline", "candidate") if i % 2 == 0 else ("candidate", "baseline")
        for label in order:
            row = sample(binaries[label], workload, affinity)
            rows[label].append(row)
            print(workload, affinity, label, row, flush=True)
        old, new = (rows[label][-1] for label in ("baseline", "candidate"))
        for key in ("files", "bytes", "available_cpus", "reps"):
            if old[key] != new[key]:
                raise RuntimeError(f"fixture/profile mismatch: {key}")
    metrics = ("first_ms", "median_ms", "p90_ms", "process_peak_rss_kib", "process_cpu_seconds")
    medians = {label: {key: statistics.median(row[key] for row in values) for key in metrics}
               for label, values in rows.items()}
    old, new = (medians[label]["median_ms"] for label in ("baseline", "candidate"))
    return {
        "workload": workload, "affinity": affinity, "pairs": pairs, "samples": rows,
        "medians": medians, "warm_median_reduction_percent": 100 * (old - new) / old,
        "candidate_faster_pairs": sum(b["median_ms"] < a["median_ms"]
                                      for a, b in zip(rows["baseline"], rows["candidate"])),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--profile", default="caller must use identical build flags", help="record exact shared build profile/flags")
    parser.add_argument("--workloads", nargs="+", default=["small", "threshold", "tiny", "metadata", "large", "damaged"],
                        choices=["small", "threshold", "tiny", "metadata", "large", "damaged"])
    parser.add_argument("--cpus", type=int, default=0, help="pin both binaries to the same N available CPUs (0 means unchanged)")
    args = parser.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    if args.pairs < 3 or not 0 <= args.cpus <= len(cpus):
        parser.error("use at least three process pairs and a valid available CPU count")
    affinity = cpus[:args.cpus] if args.cpus else None
    binaries = {"baseline": args.baseline, "candidate": args.candidate}
    hashes = {}
    for label, binary in binaries.items():
        with binary.open("rb") as handle:
            hashes[label] = hashlib.file_digest(handle, "sha256").hexdigest()
    if hashes["baseline"] == hashes["candidate"]:
        parser.error("baseline and candidate executables are identical; rebuild independently")
    result = {
        "binary_sha256": hashes,
        "build_profile": args.profile,
        "scope": "Host-only public inspect_launch; first scan after local fixture creation, not cold disk; 3 excluded warmups; process CPU/RSS include fixture setup",
        "runs": [],
    }
    for workload in args.workloads:
        result["runs"].append(compare(binaries, workload, affinity, args.pairs))
        args.output.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps([{k: v for k, v in row.items() if k != "samples"} for row in result["runs"]], indent=2))


if __name__ == "__main__":
    main()
