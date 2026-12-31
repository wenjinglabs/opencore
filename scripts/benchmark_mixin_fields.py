#!/usr/bin/env python3
"""Paired Linux-host comparison of actual MixinReuse transactions on inert inputs.

Build baseline/candidate optimizer sources with javac --release 17 separately.
This script compiles only the shared benchmark driver, uses no game files,
creates temporary hash indexes, and never downloads or executes mod code.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def stats(values):
    values = sorted(values)
    return {"n": len(values), "median": statistics.median(values),
            "p90_nearest_rank": values[math.ceil(0.9 * len(values)) - 1],
            "min": values[0], "max": values[-1]}


def summarize(rows, variants, groups, rounds):
    result = {}
    for label, selected in (("first", [0]), ("warm_last3", list(range(rounds - 3, rounds)))):
        result[label] = {}
        for key in ("wall_ns", "thread_cpu_ns", "thread_alloc_bytes"):
            values = {name: [statistics.median([
                r[key] for r in rows if r["variant"] == name and r["group"] == group
                and r["round"] in selected]) for group in range(groups)] for name in variants}
            result[label][key] = {name: stats(v) for name, v in values.items()}
            delta = [c - b for b, c in zip(values["baseline"], values["candidate"])]
            result[label][key]["paired"] = {"candidate_lower_groups": sum(x < 0 for x in delta),
                                             "median_delta": statistics.median(delta)}
    return result


def require(condition, message):
    if not condition:
        raise ValueError(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jdk", required=True, type=Path)
    parser.add_argument("--baseline-classes", required=True, type=Path)
    parser.add_argument("--candidate-classes", required=True, type=Path)
    parser.add_argument("--deps", required=True, type=Path, help="directory with ASM 9.8 jars")
    parser.add_argument("--report", required=True, type=Path, help="new report; never overwritten")
    parser.add_argument("--groups", type=int, default=12)
    parser.add_argument("--rounds", type=int, default=8)
    parser.add_argument("--cpus", default="0,1")
    args = parser.parse_args()
    require(1 <= args.groups <= 64 and 5 <= args.rounds <= 20, "invalid repetition counts")
    require(not args.report.exists() and not args.report.is_symlink(), "report already exists")
    java = args.jdk.resolve(strict=True) / "bin/java"
    javac = args.jdk.resolve(strict=True) / "bin/javac"
    deps = sorted(args.deps.resolve(strict=True).glob("*.jar"))
    require({"asm-9.8.jar", "asm-tree-9.8.jar"} <= {p.name for p in deps}, "expected ASM 9.8 jars")
    variants = {"baseline": args.baseline_classes.resolve(strict=True),
                "candidate": args.candidate_classes.resolve(strict=True)}
    class_digests = {name: hashlib.sha256((p / "io/opencore/optimizer/MixinReuse.class").read_bytes()).hexdigest()
                     for name, p in variants.items()}
    require(len(set(class_digests.values())) == 2, "identical MixinReuse class files")
    cpus = sorted(set(map(int, args.cpus.split(","))))
    require(hasattr(os, "sched_setaffinity") and set(cpus) <= os.sched_getaffinity(0)
            and len(cpus) == 2, "select two allowed Linux logical CPUs")
    sources = sorted((ROOT / "scripts/benchmarks/mixin-fields").rglob("*.java"))
    require(len(sources) == 2, "missing fixture source")
    rows = []
    fixture = (7998, 8056050, 3)
    with tempfile.TemporaryDirectory(prefix="oc-mixin-fields-") as tmp:
        bench = Path(tmp)
        compile_cp = os.pathsep.join(str(p) for p in [variants["baseline"], *deps])
        subprocess.run([str(javac), "--release", "17", "-cp", compile_cp, "-d", str(bench),
                        *map(str, sources)], check=True)
        os.sched_setaffinity(0, set(cpus))
        for group in range(args.groups):
            order = list(variants) if group % 2 == 0 else list(variants)[::-1]
            for name in order:
                cp = os.pathsep.join(str(p) for p in [bench, variants[name], *deps])
                proc = subprocess.run([str(java), "-Xms256m", "-Xmx256m", "-XX:ActiveProcessorCount=2",
                    "-cp", cp, "io.opencore.optimizer.BenchmarkMixinFields", str(args.rounds)],
                    capture_output=True, text=True, check=True, timeout=120)
                lines = proc.stdout.strip().splitlines()
                require(len(lines) == args.rounds + 1 and lines[0].startswith("fixture,")
                        and tuple(map(int, lines[0].split(",")[1:])) == fixture, "different fixture")
                for n, line in enumerate(lines[1:]):
                    typ, index, wall, cpu, allocation, count = line.split(",")
                    vals = list(map(int, [index, wall, cpu, allocation, count]))
                    require(typ == "sample" and vals[0] == n and vals[-1] == 7998
                            and min(vals[1:4]) > 0, "invalid benchmark result")
                    rows.append({"group": group, "variant": name, "round": n, "wall_ns": vals[1],
                                 "thread_cpu_ns": vals[2], "thread_alloc_bytes": vals[3], "unchanged": vals[4]})
    report = {
        "schema": 1, "scope": "Synthetic actual MixinReuse read/need/identity; no game or real loader execution.",
        "java_version": subprocess.run([str(java), "-version"], capture_output=True, text=True, check=True).stderr.strip(),
        "cpu_affinity": cpus, "active_processors": 2, "heap": "-Xms256m -Xmx256m", "fixture": fixture,
        "groups": args.groups, "rounds": args.rounds, "class_sha256": class_digests,
        "deps_sha256": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in deps},
        "summary": summarize(rows, variants, args.groups, args.rounds), "rows": rows,
    }
    with args.report.open("x", encoding="utf-8") as out:
        json.dump(report, out, separators=(",", ":"), allow_nan=False)
        out.write("\n")
    print(json.dumps(report["summary"], indent=2))


if __name__ == "__main__":
    main()
