#!/usr/bin/env python3
"""No-receipt public launch preflight/prewarm A/B with synthetic asset indexes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile
import zipfile

ID = "1.20.1"
CLIENT = ".minecraft/versions/1.20.1/1.20.1.jar"
INDEX = ".minecraft/assets/indexes/5.json"
LIMIT = 16 << 20
WORKLOADS = {
    "small_launch": ("launch", 10, True, 40),
    "dense_10k_launch": ("launch", 10_000, True, 20),
    "dense_100k_launch": ("launch", 100_000, True, 12),
    "malformed_100k_launch": ("launch", 100_000, False, 12),
    "small_prewarm": ("prewarm", 10, True, 40),
    "dense_100k_prewarm": ("prewarm", 100_000, True, 12),
}
PATTERN = re.compile(
    r"ASSET_INDEX_BENCH name=(\w+) mode=(\w+) bytes=(\d+) valid=(\d+) reps=(\d+) "
    r"median_ms=([\d.]+) p90_ms=([\d.]+) min_ms=([\d.]+) max_ms=([\d.]+) "
    r"median_heap_bytes=(\d+) max_heap_bytes=(\d+)"
)


def digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def create_fixture(root, entries, valid):
    home = root / "instances" / ID
    instance_path = home / "instance.json"
    profile = home / "launch-profile.json"
    client = home / CLIENT
    index = home / INDEX
    java = root / "runtime/extracted/jre-17/bin/java"
    jvm = root / "runtime/extracted/jre-17/lib/server/libjvm.so"

    write(instance_path, json.dumps({"id": ID, "mcVersion": ID}).encode())
    write(profile, json.dumps({
        "mainClass": "fixture.Main", "classpath": [CLIENT], "jvmArgs": [],
        "gameArgs": [], "assetsIndexName": "5", "javaMajor": 17,
    }).encode())
    client.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(client, "w", compression=zipfile.ZIP_STORED) as jar:
        jar.writestr(zipfile.ZipInfo("fixture"), b"fixture jar")
    write(java, b"synthetic local fixture, never executed")
    write(jvm, b"synthetic local fixture, never loaded")
    (home / ".minecraft/mods").mkdir(parents=True)
    index.parent.mkdir(parents=True)
    with index.open("wb") as out:
        out.write(b'{"objects":{')
        for i in range(entries):
            # Deterministic, Mojang-shaped asset references. Real asset payloads
            # are intentionally absent (no-receipt health validates only index
            # schema); none of the placeholder Java/asset data is executed.
            key = f"minecraft/textures/fixture/asset_{i:06}.png"
            size = 32 + (i * 71) % 16384
            if i == entries - 1 and not valid:
                size = "not-a-number"  # Late malformed field after valid prefix.
            row = json.dumps({key: {"hash": hashlib.sha1(key.encode()).hexdigest(), "size": size}},
                             separators=(",", ":")).encode()[1:-1]
            if i:
                out.write(b",")
            out.write(row)
        out.write(b"}}")
    assert index.stat().st_size <= LIMIT
    return [instance_path, profile, client, index, java, jvm], index.stat().st_size


def run_one(binary, root, name, mode, size, valid, reps, cpu):
    # Start each child from a fresh disposable startup hint state, then warm up
    # within that child. Input bytes and metadata stay identical.
    shutil.rmtree(root / "opencore/startup", ignore_errors=True)
    env = dict(
        os.environ, OC_INDEX_BENCH_ROOT=str(root), OC_INDEX_BENCH_NAME=name,
        OC_INDEX_BENCH_MODE=mode, OC_INDEX_BENCH_VALID="1" if valid else "0",
        OC_INDEX_BENCH_REPS=str(reps),
    )
    command = ["taskset", "-c", str(cpu), str(binary.resolve()),
               "asset_index_health_benchmark", "--ignored", "--nocapture", "--test-threads=1"]
    proc = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    output = proc.stdout.read()
    proc.stdout.close()
    _, status, usage = os.wait4(proc.pid, 0)
    proc.returncode = os.waitstatus_to_exitcode(status)
    match = PATTERN.search(output)
    if proc.returncode or not match:
        raise RuntimeError(f"{binary} failed ({proc.returncode}):\n{output}")
    fields = match.groups()
    assert fields[:2] == (name, mode)
    assert tuple(map(int, fields[2:5])) == (size, int(valid), reps)
    row = dict(zip(("median_ms", "p90_ms", "min_ms", "max_ms"), map(float, fields[5:9])))
    row.update(zip(("median_heap_bytes", "max_heap_bytes"), map(int, fields[9:])))
    row.update(process_peak_rss_kib=usage.ru_maxrss, process_cpu_seconds=usage.ru_utime + usage.ru_stime)
    return row


def compare(binaries, name, cpu, pairs, workspace):
    mode, entries, valid, reps = WORKLOADS[name]
    rows = {"baseline": [], "candidate": []}
    with tempfile.TemporaryDirectory(prefix="asset-index-bench-", dir=workspace) as tmp:
        root = Path(tmp)
        files, size = create_fixture(root, entries, valid)
        before = {str(path.relative_to(root)): digest(path) for path in files}
        for pair in range(pairs):
            order = ("baseline", "candidate") if pair % 2 == 0 else ("candidate", "baseline")
            for label in order:
                row = run_one(binaries[label], root, name, mode, size, valid, reps, cpu)
                rows[label].append(row)
                print(name, label, pair, row, flush=True)
        assert {str(path.relative_to(root)): digest(path) for path in files} == before
    metrics = ("median_ms", "p90_ms", "median_heap_bytes", "max_heap_bytes",
               "process_peak_rss_kib", "process_cpu_seconds")
    medians = {
        label: {metric: statistics.median(s[metric] for s in samples) for metric in metrics}
        for label, samples in rows.items()
    }
    old, new = (medians[label] for label in ("baseline", "candidate"))
    return {
        "workload": name, "mode": mode, "entries": entries, "index_bytes": size, "valid": valid,
        "fixture_sha256": before, "pairs": pairs, "timed_calls_per_process": reps,
        "heap_calls_per_process": 5, "samples": rows, "medians": medians,
        "candidate_faster_pairs": sum(b["median_ms"] < a["median_ms"]
                                      for a, b in zip(rows["baseline"], rows["candidate"])),
        "median_reduction_percent": 100 * (old["median_ms"] - new["median_ms"]) / old["median_ms"],
        "median_heap_reduction_percent": 100 * (old["median_heap_bytes"] - new["median_heap_bytes"]) / old["median_heap_bytes"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--profile", required=True)
    parser.add_argument("--workloads", nargs="+", choices=list(WORKLOADS), default=list(WORKLOADS))
    args = parser.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    cpu = cpus[0] if args.cpu is None else args.cpu
    if args.pairs < 3 or cpu not in cpus:
        parser.error("use at least three process pairs and an available CPU")
    binaries = {"baseline": args.baseline, "candidate": args.candidate}
    hashes = {label: digest(binary) for label, binary in binaries.items()}
    if hashes["baseline"] == hashes["candidate"]:
        parser.error("executables identical; rebuild independently")
    report = {
        "scope": "Actual public health::inspect_launch and health::prewarm local no-receipt paths. Deterministic synthetic asset index + minimal valid ZIP/JAR and fake Java files validated by Core's local check only, never run; no game, no Android, no network, no receipt or real asset payloads. Inputs generated outside each child, hashes unchanged. Three excluded warmups then timed calls with allocator bookkeeping disabled (one atomic flag branch remains per allocation). Five extra heap-measured calls separately with global allocator tracking enabled; peak logical net requested live heap increase relative to call entry, not allocator reserve or transient realloc old+new storage. Tokio current-thread runtime, no competing activities. Process RSS/CPU via wait4 includes warmup, correctness oracle, latency and memory samples, and inherited Python RSS floor. Cache generated hints removed before each process, warmed in child; fixture writes can warm OS page cache. p90 nearest rank within each process, median across alternating pairs. No Android/device FPS/startup inference.",
        "profile": args.profile, "binary_sha256": hashes, "cpu_affinity": [cpu], "runs": [],
    }
    for name in args.workloads:
        report["runs"].append(compare(binaries, name, cpu, args.pairs, args.output.parent))
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps([{k: v for k, v in row.items() if k != "samples"}
                      for row in report["runs"]], indent=2))


if __name__ == "__main__":
    main()
