#!/usr/bin/env python3
"""Read a local OpenCore v1 startup trace. No device, network or game required."""
import argparse
import json
import re
from collections import Counter, defaultdict
from pathlib import Path


def ms(ns):
    return round(ns / 1_000_000, 3)


def read_trace(path):
    spans, samples = [], []
    with path.open(encoding="utf-8") as source:
        version, zero, client, end, reason, missed = next(source).strip().split("\t")
        if version != "oc-startup-v1":
            raise ValueError("unsupported startup profile")
        for line in source:
            fields = line.rstrip("\n").split("\t")
            if fields[0] == "span":
                _, thread, start, stop, phase, name = fields
                if int(stop) < int(start):
                    raise ValueError("negative duration")
                spans.append((int(start), int(stop), phase, name, thread))
            elif fields[0] == "sample":
                _, thread, at, state, stack = fields
                samples.append((int(at), state, stack.split(";"), thread))
            else:
                raise ValueError("unrecognized trace row")
    return int(zero), client, int(end), reason, int(missed), spans, samples


def partition(spans, left, right):
    """Split one thread into disjoint intervals labelled by the innermost timed call."""
    if right <= left:
        raise ValueError("invalid window")
    stack, cursor = [], left
    for start, stop, phase, name in sorted(spans, key=lambda s: (s[0], -s[1])):
        if start >= right or stop <= left or stop == start:
            continue
        while stack and stack[-1][0] <= start:
            until, k, label = stack.pop()
            if until > cursor:
                yield cursor, until, k, label
                cursor = until
        if stack and stop > stack[-1][0]:
            raise ValueError("crossing spans on one thread")
        if start > cursor:
            k, label = stack[-1][1:] if stack else ("unprobed", "-")
            yield cursor, start, k, label
            cursor = start
        stack.append((stop, phase, name))
    while stack:
        until, k, label = stack.pop()
        if until > cursor:
            yield cursor, min(right, until), k, label
            cursor = min(right, until)
    if cursor < right:
        yield cursor, right, "unprobed", "-"


def gc_summary(path, left, right):
    # HotSpot -Xlog:gc,...:file=...:timenanos,uptimenanos. End timestamp is
    # recorded on the same monotonic time base as System.nanoTime on HotSpot.
    stops = []
    for line in path.read_text(encoding="utf-8").splitlines():
        match = re.match(r"\[(\d+)ns\].*?GC\(\d+\) Pause .*? ([0-9.]+)ms$", line)
        if match:
            end = int(match[1])
            duration = round(float(match[2]) * 1_000_000)
            overlap = min(end, right) - max(end - duration, left)
            if overlap > 0:
                stops.append(overlap)
    return {"pauses": len(stops), "totalMs": ms(sum(stops)), "longestMs": ms(max(stops, default=0))}


def estimate(samples, intervals, client, left, right):
    """Use only samples outside probes. Frame hits overlap and are not exact timings."""
    leaves, frames, states = Counter(), Counter(), Counter()
    workers = 0
    pos = 0
    for at, state, trace, thread in sorted(samples):
        if not left <= at < right:
            continue
        if thread != client:
            workers += 1
            continue
        while intervals[pos][1] <= at:
            pos += 1
        if intervals[pos][2] != "unprobed":
            continue
        states[state] += 1
        leaves[trace[0]] += 1
        frames.update(set(trace))
    return {"clientSamplesOutsideProbes": sum(states.values()), "states": states,
            "workerSamplesSeparate": workers, "topLeaves": dict(leaves.most_common(25)),
            "frameHits": dict(sorted(frames.items(), key=lambda row: (-row[1], row[0])))}


def analyze(path, gc=None):
    zero, client, end, reason, missed, spans, samples = read_trace(path)
    main = [(a, b, k, n) for a, b, k, n, tid in spans if tid == client]
    listed = next((b for _, b, k, _ in main if k == "modList"), None)
    last = max([t for t, _, _, tid in samples if tid == client] + [b for _, b, _, _ in main] + [zero])
    left, right = listed if listed is not None else zero, end or last
    intervals = list(partition(main, left, right))
    exclusive = Counter()
    details = defaultdict(Counter)
    for a, b, k, name in intervals:
        exclusive[k] += b - a
        details[k, name]["own"] += b - a
    if sum(exclusive.values()) != right - left:
        raise ValueError("incomplete coverage")
    calls = Counter()
    for a, b, k, name in main:
        if b <= left or a >= right:
            continue
        calls[k] += 1
        details[k, name]["inclusive"] += min(b, right) - max(a, left)
        details[k, name]["calls"] += 1

    def ranking(kind, limit=None):
        rows = [{"name": n, "calls": v["calls"], "inclusiveMs": ms(v["inclusive"]),
                 "exclusiveMs": ms(v["own"])} for (k, n), v in details.items() if k == kind]
        return sorted(rows, key=lambda row: (-row["inclusiveMs"], row["name"]))[:limit]

    data = {
        "schema": 1, "stop": reason, "missed": missed, "spans": len(spans), "samples": len(samples),
        "window": {"from": "modListEnd" if listed is not None else "agentStart",
                   "to": "firstReport" if end else "lastObserved",
                   "startAfterAgentMs": ms(left - zero), "durationMs": ms(right - left)},
        "earlySpans": [{"phase": k, "startAfterAgentMs": ms(a - zero), "durationMs": ms(b - a)}
                       for a, b, k, n in main if b <= left and k not in ("classBytes", "mixin")],
        "exclusiveClientMs": {k: ms(v) for k, v in exclusive.most_common()},
        "clientCalls": calls, "modEntrypoints": ranking("mod"),
        "slowMixinCallsByClass": ranking("mixin", 30),
        "samplesOutsideProbes": estimate(samples, intervals, client, left, right),
    }
    if gc is not None:
        data["overlappingGc"] = gc_summary(gc, left, right)
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--gc", type=Path, help="optional HotSpot log with timenanos as first decorator")
    parser.add_argument("-o", "--output", type=Path)
    args = parser.parse_args()
    result = analyze(args.trace, args.gc)
    if args.output:
        args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(result["window"])
    print("Exclusive client ms", result["exclusiveClientMs"])
    print("Entrypoints (inclusive ms, excluding timed children ms)")
    for item in result["modEntrypoints"][:10]:
        print(item["name"], item["inclusiveMs"], item["exclusiveMs"])
    if result["stop"] != "report" or result["missed"] or result["window"]["from"] != "modListEnd":
        print("Partial trace. Check stop, missed and window before interpreting.")
