#!/usr/bin/env python3
"""Validate deterministic Sides rows; never attest device identity or timing."""
import argparse
import csv
import io
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIELDS = ["case", "round", "order", "queries", "a_thread_ns", "b_thread_ns",
          "c_thread_ns", "trace_checksum", "callbacks_per_cycle", "fixture_checksum"]
FIXED = ["order", "queries", "trace_checksum", "callbacks_per_cycle", "fixture_checksum"]
MAX_BYTES = 128 * 1024
MAX_ROWS = 168
MAX_U64 = (1 << 64) - 1
HEX = re.compile(r"[0-9a-f]{16}\Z")
DEC = re.compile(r"(?:0|[1-9][0-9]{0,19})\Z")


def need(ok, message):
    if not ok:
        raise ValueError(message)


def number(value, low=0, high=MAX_U64):
    need(isinstance(value, str) and DEC.fullmatch(value) is not None, "invalid integer")
    n = int(value)
    need(low <= n <= high, "integer outside allowed bounds")
    return n


def load(path):
    with Path(path).open("rb") as f:
        data = f.read(MAX_BYTES + 1)
    need(len(data) <= MAX_BYTES, "report too large")
    reader = csv.DictReader(io.StringIO(data.decode("utf-8"), newline=""), strict=True)
    need(reader.fieldnames == FIELDS, "unexpected CSV header")
    rows = {}
    for row in reader:
        need(len(rows) < MAX_ROWS, "too many rows")
        need(set(row) == set(FIELDS) and all(v is not None for v in row.values()), "invalid CSV row")
        key = (row["case"], number(row["round"], high=23))
        need(key not in rows, "duplicate case/round")
        need(row["order"] in ("ABC", "ACB", "BAC", "BCA", "CAB", "CBA"), "bad arm order")
        number(row["queries"], low=1, high=512000)
        for field in ("a_thread_ns", "b_thread_ns", "c_thread_ns"):
            number(row[field], low=1)
        number(row["callbacks_per_cycle"])
        need(all(HEX.fullmatch(row[field]) for field in ("trace_checksum", "fixture_checksum")),
             "invalid checksum")
        rows[key] = row
    need(rows, "empty report")
    return rows


def compare(device, host):
    need(set(device) == set(host), "missing/extra cases or rounds")
    for key, row in device.items():
        need(all(row[field] == host[key][field] for field in FIXED),
             f"fixture/order mismatch {key}")


def reference_path(device):
    profiles = {
        (42, "32000"): HERE / "host-quick.csv",       # bench 16 6
        (42, "64000"): HERE / "host-quick-32.csv",    # delivered ZIP: bench 32 6
        (168, "512000"): HERE / "../../mesher-followup/sides/host.csv",  # bench 256 24
    }
    queries = {r["queries"] for r in device.values()}
    need(len(queries) == 1, "inconsistent query counts")
    path = profiles.get((len(device), next(iter(queries))))
    need(path is not None, "unsupported profile; supply matching reference explicitly")
    return path.resolve()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("device", type=Path)
    p.add_argument("reference", type=Path, nargs="?")
    args = p.parse_args()
    try:
        device = load(args.device)
        reference = args.reference or reference_path(device)
        compare(device, load(reference))
    except (OSError, UnicodeError, ValueError, csv.Error) as exc:
        p.exit(1, "Invalid Sides report: " + str(exc) + "\n")
    print(f"PASS {len(device)} matched deterministic trace rows; CPU timing is device-reported only")


if __name__ == "__main__":
    main()
