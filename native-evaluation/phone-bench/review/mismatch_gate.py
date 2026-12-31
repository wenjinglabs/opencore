#!/usr/bin/env python3
"""In a temporary host-only copy, inject a late wrong result; verify native reports return zero timings."""
import ctypes as ct, json, os, pathlib, shutil, subprocess, tempfile
root=pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    target=pathlib.Path(tmp); shutil.copytree(root/"native"/"src",target/"src")
    src=target/"src"/"lib.rs"; s=src.read_text()
    # After measurement, only break the last case in the report. Earlier valid measurements
    # have already accumulated in the partial buffer. This edit is never linked into Android.
    original='if scratch!=expected'
    if original not in s:original='if scratch != expected'
    assert s.count(original)==1,"refresh test anchor"
    s=s.replace(original,'if CAND && data.len()==8192 && data.windows(2).all(|p|p[0]>p[1]) { scratch.pop(); }\n    '+original); src.write_text(s)
    lib=target/"libreview.so"
    subprocess.run([os.environ.get("RUSTC","rustc"),"--edition=2024","--crate-type=cdylib","-Copt-level=3","-Cpanic=abort",str(src),"-o",str(lib)],check=True)
    v=ct.CDLL(str(lib)); v.opencore_bench_run.argtypes=[ct.c_int32];v.opencore_bench_run.restype=ct.c_void_p
    v.opencore_bench_free.argtypes=[ct.c_void_p];v.opencore_bench_free.restype=None
    for prof,err in [(0,"topk_exact_output_mismatch"),(1,"topk_exact_output_mismatch"),(-1,"invalid_profile")]:
        buf=v.opencore_bench_run(prof)
        assert buf
        try: actual=json.loads(ct.string_at(buf))
        finally:v.opencore_bench_free(buf)
        assert actual=={"schema_version":1,"status":"error","error":err},actual
        print("PASS",prof,err,"no results/times")
