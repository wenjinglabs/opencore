#!/usr/bin/env python3
"""Compare optimized host Core binaries on the 152 verified TVE 7.28 JARs.

Example (from the repository root on Linux; Python 3.11+):
    python3 -B scripts/headless_tve_ab.py --mods /path/to/verified/mods \
        --baseline /path/to/baseline --candidate /path/to/candidate \
        --report /tmp/tve-ab.json

Both binaries must support --prewarm-first. No downloading or JVM execution.
The input directory is only read. We copy and check the published JARs inside a
private temporary directory, create only the graph fixture's two JSON profiles,
then remove only its generated hint between runs. The fixture is discarded on
exit. Do not interpret page-cache-warm host data as Android game startup.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path, PurePosixPath
import shutil
import statistics
import subprocess
import tempfile

INSTANCE = "real-tve-7.28-graph-only"
DOC = "the-vanilla-experience-7.28"
MANIFEST_SHA256 = "0b4d1fa69e16b10213d18fe5ccbbc7f1a4fe489aed346b94a602b3528d76cef1"
EXPECTED_ISSUES = {"ERROR": {"ASSET_INDEX_INVALID": 1, "CLASSPATH_MISSING": 1, "JAVA_MISSING": 1}}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha_file(path, algorithm="sha256"):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, algorithm).hexdigest()


def check_mods(directory, rows):
    """Exactly this JAR inventory. Do not follow a link in place of a JAR."""
    require(directory.is_dir() and not directory.is_symlink(), "expected real mods directory")
    actual = {p.name for p in directory.iterdir() if p.suffix.lower() == ".jar"}
    require(actual == set(rows) and len(actual) == 152, "expected exactly the pinned 152 mod JARs")
    for name, row in rows.items():
        path = directory / name
        require(path.is_file() and not path.is_symlink(), "expected regular mod JAR")
        require(path.stat().st_size == row["expected_size"], "mod size mismatch")
        for algorithm in ("sha1", "sha512", "sha256"):
            key = "sha256" if algorithm == "sha256" else "expected_" + algorithm
            require(sha_file(path, algorithm) == row[key], "mod digest mismatch")


def make_fixture(repo, src, root):
    docs = repo / "docs/benchmarks"
    source = json.loads((docs / (DOC + "-sources.json")).read_text(encoding="utf-8"))
    require(source["pack"]["manifest_sha256"] == MANIFEST_SHA256, "wrong source manifest")
    profile = json.loads((docs / (DOC + "-core-host.json")).read_text(encoding="utf-8"))["local_fixture_profile"]
    require(profile["instance_json"]["id"] == INSTANCE, "wrong graph-only profile")
    rows = {}
    for row in source["files"]:
        relative = PurePosixPath(row["path"])
        require(len(relative.parts) == 2 and relative.parts[0] == "mods"
                and relative.suffix == ".jar" and "\\" not in relative.name, "invalid source path")
        require(relative.name not in rows, "duplicate source filename")
        rows[relative.name] = row
    check_mods(src, rows)
    home = root / "instances" / INSTANCE
    copied = home / ".minecraft/mods"
    copied.mkdir(parents=True)
    for name in rows:
        shutil.copy2(src / name, copied / name)
    check_mods(copied, rows)
    for key, name in (("instance_json", "instance.json"), ("launch_profile_json", "launch-profile.json")):
        (home / name).write_text(json.dumps(profile[key]), encoding="utf-8")
    return copied, rows


def run_one(binary, root, first, tracked, n):
    # No caller-supplied install or marker can authorize deletion. Root was
    # privately allocated by TemporaryDirectory; refuse links in its hint path.
    startup = root / "opencore/startup"
    hint = startup / (INSTANCE + ".json")
    require(not (root / "opencore").is_symlink() and not startup.is_symlink()
            and not hint.is_symlink(), "unexpected link in private hint path")
    if hint.exists():
        require(hint.is_file(), "unexpected hint type")
        hint.unlink()
    command = [str(binary), "--fixture", str(root), "--instance", INSTANCE, "--prewarm", str(n)]
    if first:
        command.append("--prewarm-first")
    if not tracked:
        command.append("--timing-only")
    proc = subprocess.run(command, capture_output=True, text=True, timeout=120)
    require(proc.returncode == 1 and len(proc.stdout) < 65536, "unexpected Core result")
    data = json.loads(proc.stdout)
    require(data["schema"] == 1 and data["passed"] is False, "expected incomplete graph-only instance")
    require(data["readonly"]["issue_counts"] == EXPECTED_ISSUES, "unexpected Core diagnostics")
    require(data["prewarm_first"] is first and data["prewarm_may_write_hints"] is True
            and data["timings_include_allocator_tracking"] is tracked, "unexpected operation order or tracking")
    require(all(data[k] is False for k in ("game_started", "graphics_tested", "network_enabled", "account_accessed")),
            "unexpected benchmark scope")
    require(len(data["prewarm"]) == n, "wrong sample count")
    for i, row in enumerate(data["prewarm"]):
        expected = (0, 152, True, False) if i else (152, 0, False, True)
        actual = (row["mods_opened"], row["mods_reused"], row["graph_reused"], row["published"])
        require(actual == expected, "mod graph/hint counters differ from baseline")
        require(row["jars_checked"] == row["jars_reused"] == row["runtime_verified"] == 0, "unexpected game files")
    for row in [data["readonly"], *data["prewarm"]]:
        require(math.isfinite(row["elapsed_ms"]) and row["elapsed_ms"] >= 0, "invalid duration")
        peak = row["peak_heap_bytes"]
        require((type(peak) is int and peak >= 0) if tracked else peak is None, "wrong heap cohort")
    require(hint.is_file() and not hint.is_symlink(), "expected newly published hint")
    return data


def design(names, group):
    """Balance order of variants and first-operation vs post-health cohorts."""
    for first in ((True, False) if group % 2 == 0 else (False, True)):
        reverse = ((group // 2) % 2 == 0) != first
        for name in reversed(names) if reverse else names:
            yield name, first


def stats(values):
    ordered = sorted(values)
    return {"n": len(ordered), "median": statistics.median(ordered),
            "p90_nearest_rank": ordered[math.ceil(0.9 * len(ordered)) - 1],
            "min": ordered[0], "max": ordered[-1]}


def summarize(runs, names):
    summary, paired = {}, {}
    for tracked in (False, True):
        metric = "peak_heap_bytes" if tracked else "elapsed_ms"
        if not any(run["tracked"] == tracked for run in runs):
            continue
        order_stats = {}
        summary["heap_bytes" if tracked else "timing_ms"] = order_stats
        for label, first in (("first_operation", True), ("after_readonly", False)):
            groups = {}
            order_stats[label] = {}
            for name in names:
                selected = [x["report"] for x in runs
                            if x["variant"] == name and x["prewarm_first"] == first and x["tracked"] == tracked]
                cold = [r["prewarm"][0][metric] for r in selected]
                warm = [[s[metric] for s in r["prewarm"][1:]] for r in selected]
                readonly = [r["readonly"][metric] for r in selected]
                groups[name] = {"no_hint": cold, "warm": [statistics.median(w) for w in warm], "readonly": readonly}
                order_stats[label][name] = {"no_hint": stats(cold), "warm": stats([v for w in warm for v in w]),
                                            "readonly": stats(readonly)}
            if tracked or "candidate" not in names:
                continue
            paired[label] = {}
            for key, baseline in groups["baseline"].items():
                changes = [c - b for c, b in zip(groups["candidate"][key], baseline)]
                paired[label][key] = {"groups": len(changes), "candidate_lower_in_groups": sum(d < 0 for d in changes),
                                      "median_paired_delta_ms": statistics.median(changes)}
    return summary, paired


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mods", required=True, type=Path)
    parser.add_argument("--baseline", required=True, type=Path)
    parser.add_argument("--candidate", type=Path)
    parser.add_argument("--report", required=True, type=Path, help="new file; existing paths are never overwritten")
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--work-dir", type=Path, default=Path.cwd(),
                        help="existing parent on the intended filesystem for the temporary fixture")
    parser.add_argument("--cpu", type=int, help="logical CPU (default: lowest allowed)")
    parser.add_argument("--groups", type=int, default=12)
    parser.add_argument("--tracked-groups", type=int, default=3)
    parser.add_argument("--prewarms", type=int, default=4)
    args = parser.parse_args()
    require(__debug__, "do not use optimized Python (-O)")
    require(hasattr(os, "sched_setaffinity"), "this benchmark requires Linux CPU affinity")
    require(1 <= args.groups <= 64 and 0 <= args.tracked_groups <= 16 and 2 <= args.prewarms <= 20,
            "groups 1..64, tracked groups 0..16, prewarms 2..20")
    require(not args.report.exists() and not args.report.is_symlink(), "report already exists")
    require(args.mods.absolute() == args.mods.resolve(), "input path must not contain symlinks")
    binaries = {"baseline": args.baseline.resolve(strict=True)}
    if args.candidate:
        binaries["candidate"] = args.candidate.resolve(strict=True)
    digests = {name: sha_file(path) for name, path in binaries.items()}
    require(len(set(digests.values())) == len(binaries), "identical baseline and candidate binaries")
    cpus = sorted(os.sched_getaffinity(0))
    cpu = args.cpu if args.cpu is not None else cpus[0]
    require(cpu in cpus, "outside current CPU affinity")
    os.sched_setaffinity(0, {cpu})
    runs = []
    require(args.work_dir.is_dir() and not args.work_dir.is_symlink(), "work directory must exist and not be a link")
    with tempfile.TemporaryDirectory(prefix="opencore-tve-bench-", dir=args.work_dir.resolve()) as temp:
        root = Path(temp)
        copied, rows = make_fixture(args.repo, args.mods, root)
        for tracked, groups in ((False, args.groups), (True, args.tracked_groups)):
            for group in range(groups):
                for name, first in design(list(binaries), group):
                    data = run_one(binaries[name], root, first, tracked, args.prewarms)
                    runs.append({"variant": name, "group": group, "prewarm_first": first,
                                 "tracked": tracked, "report": data})
        check_mods(copied, rows)
        check_mods(args.mods, rows)
    summary, pairs = summarize(runs, list(binaries))
    report = {"schema": 1, "scope": "Host graph only; inputs pre-read; no OS cache flush, Android or game run.",
              "cpu": cpu, "architecture": os.uname().machine, "affinity_before_pin": cpus,
              "manifest_sha256": MANIFEST_SHA256, "binaries_sha256": digests, "timing_groups": args.groups,
              "tracked_groups": args.tracked_groups, "prewarms_per_process": args.prewarms,
              "summary": summary, "paired": pairs, "runs": runs}
    with args.report.open("x", encoding="utf-8") as output:
        json.dump(report, output, separators=(",", ":"), allow_nan=False)
        output.write("\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
