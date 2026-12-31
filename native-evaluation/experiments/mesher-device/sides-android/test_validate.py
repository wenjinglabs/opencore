"""Offline tests for quick-profile compatibility and malformed CSV rejection."""
import csv
import io
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
VALIDATE = HERE / "validate.py"
REFERENCE = HERE / "host-quick-32.csv"


def run(path, optimized=False):
    return subprocess.run([sys.executable, *(["-O"] if optimized else []),
                           str(VALIDATE), str(path)], capture_output=True, text=True)


def expect(condition, message):
    if not condition:
        raise RuntimeError(message)


def mutated(field, value):
    rows = list(csv.DictReader(io.StringIO(REFERENCE.read_text())))
    rows[0][field] = value
    stream = io.StringIO()
    writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
    writer.writeheader()
    writer.writerows(rows)
    return stream.getvalue()


def main():
    for reference in (HERE / "host-quick.csv", REFERENCE,
                      HERE / "../../mesher-followup/sides/host.csv"):
        expect(run(reference).returncode == 0, f"valid fixture rejected: {reference.name}")
    invalid = {
        "round": mutated("round", "-1"),
        "order": mutated("order", "AAA"),
        "queries": mutated("queries", "32000"),
        "trace": mutated("trace_checksum", "0000000000000000"),
        "fixture": mutated("fixture_checksum", "0000000000000000"),
        "time": mutated("a_thread_ns", "0"),
        "time-overflow": mutated("b_thread_ns", "18446744073709551616"),
        "time-float": mutated("c_thread_ns", "1.5"),
        "missing-row": "\n".join(REFERENCE.read_text().splitlines()[:-1]) + "\n",
        "duplicate-row": REFERENCE.read_text() + REFERENCE.read_text().splitlines()[1] + "\n",
        "wrong-header": REFERENCE.read_text().replace("case,round", "case,case", 1),
        "extra-value": REFERENCE.read_text().replace("\n", ",unexpected\n", 1),
        "empty": "",
        "oversize": "x" * (128 * 1024 + 1),
    }
    with tempfile.TemporaryDirectory() as temp:
        path = pathlib.Path(temp) / "report.csv"
        for name, content in invalid.items():
            path.write_text(content)
            for optimized in (False, True):
                r = run(path, optimized)
                expect(r.returncode != 0 and not r.stdout, f"accepted {name}, optimized={optimized}")
    print(f"PASS 3 supported profiles and {len(invalid) * 2} malformed validations in normal/-O modes")


if __name__ == "__main__":
    main()
