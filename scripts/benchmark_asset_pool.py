#!/usr/bin/env python3
"""Independent host A/B of asset_pool equality, latency, and call-level heap."""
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

LIMIT = 16 * 1024 * 1024
WORKLOADS = {
    "two": (2, "equal", 128),
    "small": (8192, "equal", 128),
    "one_mib": (1 << 20, "equal", 32),
    "four_mib": (4 << 20, "equal", 20),
    "max": (LIMIT, "equal", 12),
    "max_first_diff": (LIMIT, "first", 12),
    "max_last_diff": (LIMIT, "last", 12),
}
PATTERN = re.compile(
    r"ASSET_POOL_BENCH name=(\w+) bytes=(\d+) equal=(\d+) reps=(\d+) "
    r"first_ms=([\d.]+) median_ms=([\d.]+) p90_ms=([\d.]+) "
    r"min_ms=([\d.]+) max_ms=([\d.]+) first_heap_bytes=(\d+) "
    r"median_heap_bytes=(\d+) max_heap_bytes=(\d+)"
)


def digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def write_index(path, size):
    """Stream a deterministic JSON-shaped index of exactly size bytes."""
    with path.open("wb") as out:
        if size == 2:
            out.write(b"{}")
            return
        prefix, tail, closing = b'{"objects":{', b'},"padding":"', b'"}'
        remaining = size - len(prefix) - len(tail) - len(closing)
        assert remaining >= 0
        out.write(prefix)
        i = 0
        while True:
            key = f"fixture/data-{i:08}"
            entry = json.dumps(
                {key: {"hash": hashlib.sha1(key.encode()).hexdigest(), "size": i % 8192 + 1}},
                separators=(",", ":"),
            )[1:-1].encode()
            if i:
                entry = b"," + entry
            if len(entry) > remaining:
                break
            out.write(entry)
            remaining -= len(entry)
            i += 1
        out.write(tail)
        block = b"x" * 65536
        while remaining:
            count = min(remaining, len(block))
            out.write(block[:count])
            remaining -= count
        out.write(closing)
    assert path.stat().st_size == size


def create_fixture(root, size, mode):
    key = "b" * 64
    instance = root / "instances/one"
    private = instance / ".minecraft/assets/indexes/5.json"
    pool = root / "opencore/asset-pools" / key / ".minecraft/assets"
    shared = pool / "indexes/5.json"
    private.parent.mkdir(parents=True)
    shared.parent.mkdir(parents=True)
    (pool / "objects").mkdir()
    (instance / "asset-pool.id").write_text(key)
    write_index(private, size)
    shutil.copyfile(private, shared)
    if mode != "equal":
        # Keep size identical; asset_pool compares exact bytes, not JSON meaning.
        offset = 1 if mode == "first" else size - 3
        with shared.open("r+b") as out:
            out.seek(offset)
            old = out.read(1)
            out.seek(offset)
            out.write(b"y" if old != b"y" else b"z")
    return private, shared


def run_one(binary, root, name, size, mode, reps, cpu):
    env = dict(
        os.environ,
        OPENCORE_ASSET_BENCH_ROOT=str(root),
        OPENCORE_ASSET_BENCH_NAME=name,
        OPENCORE_ASSET_BENCH_SIZE=str(size),
        OPENCORE_ASSET_BENCH_EQUAL="1" if mode == "equal" else "0",
        OPENCORE_ASSET_BENCH_REPS=str(reps),
    )
    command = [
        "taskset", "-c", str(cpu), str(binary.resolve()),
        "asset_pool_index_benchmark", "--ignored", "--nocapture", "--test-threads=1",
    ]
    proc = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    output = proc.stdout.read()
    proc.stdout.close()
    _, status, usage = os.wait4(proc.pid, 0)
    proc.returncode = os.waitstatus_to_exitcode(status)
    match = PATTERN.search(output)
    if proc.returncode or not match:
        raise RuntimeError(f"{binary} failed ({proc.returncode}):\n{output}")
    fields = match.groups()
    assert fields[0] == name
    assert tuple(map(int, fields[1:4])) == (size, int(mode == "equal"), reps)
    row = dict(zip(("first_ms", "median_ms", "p90_ms", "min_ms", "max_ms"), map(float, fields[4:9])))
    row.update(zip(("first_heap_bytes", "median_heap_bytes", "max_heap_bytes"), map(int, fields[9:])))
    row.update(process_peak_rss_kib=usage.ru_maxrss,
               process_cpu_seconds=usage.ru_utime + usage.ru_stime)
    return row


def compare(binaries, name, cpu, pairs, workspace):
    size, mode, reps = WORKLOADS[name]
    rows = {"baseline": [], "candidate": []}
    # Fixture construction, checksums and cleanup are in the parent, outside
    # the child test processes and every timed/allocator-measured API call.
    with tempfile.TemporaryDirectory(prefix="asset-pool-bench-", dir=workspace) as tmp:
        root = Path(tmp)
        files = create_fixture(root, size, mode)
        before = [digest(path) for path in files]
        assert (before[0] == before[1]) == (mode == "equal")
        for i in range(pairs):
            order = ("baseline", "candidate") if i % 2 == 0 else ("candidate", "baseline")
            for label in order:
                row = run_one(binaries[label], root, name, size, mode, reps, cpu)
                rows[label].append(row)
                print(name, label, row, flush=True)
        assert [digest(path) for path in files] == before, "benchmark must not mutate inputs"
    metrics = ("first_ms", "median_ms", "p90_ms", "median_heap_bytes", "max_heap_bytes",
               "process_peak_rss_kib", "process_cpu_seconds")
    medians = {
        label: {metric: statistics.median(row[metric] for row in samples) for metric in metrics}
        for label, samples in rows.items()
    }
    old, new = (medians[label]["median_ms"] for label in ("baseline", "candidate"))
    return {
        "workload": name, "bytes_per_index": size, "comparison": mode,
        "fixture_sha256": before, "cpu_affinity": [cpu], "pairs": pairs,
        "timed_calls_per_process": reps, "samples": rows, "medians": medians,
        "candidate_faster_pairs": sum(b["median_ms"] < a["median_ms"]
                                      for a, b in zip(rows["baseline"], rows["candidate"])),
        "warm_median_reduction_percent": 100 * (old - new) / old,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--profile", default="caller must use identical build flags")
    parser.add_argument("--workloads", nargs="+", choices=list(WORKLOADS), default=list(WORKLOADS))
    args = parser.parse_args()
    cpus = sorted(os.sched_getaffinity(0))
    cpu = cpus[0] if args.cpu is None else args.cpu
    if args.pairs < 3 or cpu not in cpus:
        parser.error("use at least three process pairs and an available CPU")
    binaries = {"baseline": args.baseline, "candidate": args.candidate}
    hashes = {label: digest(binary) for label, binary in binaries.items()}
    if hashes["baseline"] == hashes["candidate"]:
        parser.error("baseline and candidate executables are identical; rebuild independently")
    report = {
        "scope": "Actual public asset_pool calls. Externally generated fixtures, same bytes, no Android/game. First scan may have warm page cache. Three excluded warmups. Logical requested live heap delta per call from counting global allocator (not allocator reserve), and wait4 whole-child CPU/RSS excluding fixture creation. Allocator instrumentation affects timings.",
        "build_profile": args.profile, "binary_sha256": hashes, "runs": [],
    }
    for workload in args.workloads:
        report["runs"].append(compare(binaries, workload, cpu, args.pairs, args.output.parent))
        args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps([{k: v for k, v in r.items() if k != "samples"} for r in report["runs"]], indent=2))


if __name__ == "__main__":
    main()
