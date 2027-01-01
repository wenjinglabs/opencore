#!/usr/bin/env python3
"""Check literal Core exit-worker ownership on Linux using an authored fake VM."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import resource
import shutil
import signal
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
NATIVE = ROOT / "native"
STUB = NATIVE / "tests/host_surface_stubs"
HARNESS = NATIVE / "tests/jvm_exit_host.c"

# Independently written exact child-event oracle; no log-derived expectation.
P = "PUBLISHED CREATE_OK WORKER_HELD"
R = "RETIRE DESTROY_ENTER DESTROY_RETURN OWNER_RETURN"
S = "ALLOW_WORKER WORKER_RUN WORKER_RETURN"
T = (P + " SCHEDULED_DUP_OK ALLOW_WORKER WORKER_RUN ATTACH_ENTER "
     "ATTACHING_DUP_OK")
W = T + " RETIRE RETIRE_WAIT SPURIOUS RETIRE_WAIT STILL_WAITING"
E = "ALLOW_LOOKUP FIND_SYSTEM FIND_EXIT CALL_EXIT_0 FALLBACK_RETURN"
CASES = {
    "admission": (42, "ADMISSION_RESET GENERATION_MAX IDLE_ALIVE"),
    "stale": (42, f"{P} {R} {S} STALE_SAFE"),
    "old-generation": (42, f"{P} {R} {P} {S} OLD_GENERATION_SAFE {R} {S} GENERATION_SAFE"),
    "lease-success": (0, f"{W} ALLOW_ATTACH ATTACH_OK DESTROY_ENTER DESTROY_WAITING {E}"),
    "attach-fail": (0, f"{W} ALLOW_ATTACH ATTACH_FAIL"),
    "force-attaching": (1, f"{W} FORCE"),
    "force-attached": (1, f"{T} ALLOW_ATTACH ATTACH_OK ATTACHED_DUP_OK RETIRE DESTROY_ENTER DESTROY_WAITING FORCE"),
}

def ck(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ndk", type=Path, required=True,
                        help="installed official Android NDK 27.0.12077973 root")
    parser.add_argument("--output", type=Path, required=True,
                        help="new output directory; failures are retained")
    args = parser.parse_args()
    ck(platform.system() == "Linux" and platform.machine() == "x86_64",
       "this test requires Linux x86_64/glibc and host GNU ld")
    ndk = args.ndk.resolve(strict=True)
    tc = ndk / "toolchains/llvm/prebuilt/linux-x86_64"
    clang = tc / "bin/clang"
    header = tc / "sysroot/usr/include/jni.h"
    builtins = tc / "lib/clang/18/include"
    ck("Pkg.Revision = 27.0.12077973" in (ndk / "source.properties").read_text().splitlines(),
       "use the tested official NDK r27 revision")
    ck(clang.is_file() and header.is_file() and builtins.is_dir()
       and Path("/usr/bin/ld").is_file() and Path("/usr/include/x86_64-linux-gnu").is_dir(),
       "required NDK and host compiler inputs are unavailable")
    # Private new destination, no overwrite and no automatic cleanup of failures.
    out = args.output.absolute()
    ck(not out.exists() and not out.is_symlink(), "output must be a new directory")
    out.mkdir(mode=0o700)
    out = out.resolve(strict=True)
    for name in ("include", "home", "tmp"):
        (out / name).mkdir(mode=0o700)
    shutil.copyfile(header, out / "include/jni.h")
    ck(sha(header) == sha(out / "include/jni.h"), "JNI header copy differs")
    files = [Path(__file__).resolve(), HARNESS, NATIVE / "jvm_launcher.c",
             NATIVE / "surface_bridge.c", NATIVE / "opencore_bridge.h", header,
             *sorted(p for p in STUB.rglob("*") if p.is_file())]
    before = {str(p): sha(p) for p in files}
    (out / "source-sha256.json").write_text(json.dumps(before, indent=2, sort_keys=True) + "\n")
    env = {"PATH": "/usr/bin:/bin", "LANG": "C", "LC_ALL": "C", "TZ": "UTC",
           "HOME": str(out / "home"), "TMPDIR": str(out / "tmp")}
    start = time.monotonic()
    rows = []
    cancelled = False

    def cancel(signum, frame):
        nonlocal cancelled
        cancelled = True

    signal.signal(signal.SIGTERM, cancel)
    signal.signal(signal.SIGINT, cancel)

    def guard():
        available = int(next(x for x in Path("/proc/meminfo").read_text().splitlines()
                             if x.startswith("MemAvailable:")).split()[1]) * 1024
        ck(not cancelled and time.monotonic() - start < 240
           and shutil.disk_usage(out).free >= 1024**3 and available >= 512 * 1024**2,
           "cancel/resource/time guard")

    def run(label, argv, timeout, cap, status=0, expected=None):
        guard()
        cmd = list(map(str, argv))
        p = None
        reason = "normal"
        rc = None
        stdout, stderr = out / (label + ".stdout"), out / (label + ".stderr")

        def limits():
            resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
            resource.setrlimit(resource.RLIMIT_FSIZE, (cap, cap))

        try:
            with stdout.open("xb") as o, stderr.open("xb") as e:
                p = subprocess.Popen(cmd, cwd=out, env=env, stdin=subprocess.DEVNULL,
                                     stdout=o, stderr=e, start_new_session=True,
                                     preexec_fn=limits)
                deadline = min(start + 240, time.monotonic() + timeout)
                while p.poll() is None:
                    guard()
                    ck(time.monotonic() < deadline, "child deadline")
                    time.sleep(.05)
                rc = p.wait()
                ck(rc == status, "unexpected child status")
        except BaseException as exc:
            reason = type(exc).__name__ + ": " + str(exc)[:160]
        finally:
            if p is not None:
                if p.poll() is None:
                    try:
                        os.killpg(p.pid, signal.SIGTERM)
                    except ProcessLookupError:
                        pass
                    try:
                        p.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        try:
                            os.killpg(p.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                        try:
                            p.wait(timeout=3)
                        except subprocess.TimeoutExpired:
                            reason += "; own child unconfirmed"
                rc = p.poll()
        rows.append({"label": label, "argv": cmd, "exit": rc, "reason": reason})
        (out / "commands.json").write_text(json.dumps(rows, indent=2) + "\n")
        ck(reason == "normal" and rc == status, label + " failed; evidence retained")
        ck(stderr.stat().st_size == 0 and stdout.stat().st_size < cap,
           label + " unexpected stderr/output bound")
        if expected is not None:
            ck(stdout.read_bytes() == ("\n".join(expected.split()) + "\n").encode("ascii"),
               label + " unexpected event trace")
        else:
            ck(stdout.stat().st_size == 0, label + " unexpected compiler stdout")
        guard()

    # Whole official NDK sysroot is NOT injected into a glibc build: isolate
    # the exact NDK JNI header. Compile the actual production C with its native
    # strict warnings. Existing monotonic compatibility header only for Surface.
    driver = [clang, "--target=x86_64-linux-gnu", "--gcc-toolchain=/usr", "--sysroot=/"]
    cc = [*driver, "-fPIE", "-nostdinc", "-isystem", builtins,
          "-isystem", "/usr/include/x86_64-linux-gnu", "-isystem", "/usr/include",
          "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror", "-pthread",
          "-D_GNU_SOURCE", "-DANDROID_LOG_ERROR=6", "-finput-charset=UTF-8",
          "-I", out / "include", "-I", STUB, "-I", NATIVE]
    objects = []
    for label, source, flags in (
        ("harness", HARNESS, []),
        ("surface", NATIVE / "surface_bridge.c", ["-include", STUB / "pthread_compat.h"]),
        ("platform", STUB / "platform.c", []),
    ):
        obj = out / (label + ".o")
        run(label + "-compile", [*cc, *flags, "-c", source, "-o", obj], 60, 16 * 1024**2)
        objects.append(obj)
    binary = out / "jvm-exit-host"
    run("link", [*driver, "-pie", "--ld-path=/usr/bin/ld", "-pthread", *objects,
                 "-ldl", "-lm", "-o", binary], 60, 16 * 1024**2)
    for name, (status, expected) in CASES.items():
        run(name, [binary, name], 8, 64 * 1024, status, expected)
    ck(all(sha(p) == before[str(p)] for p in files) and sha(header) == sha(out / "include/jni.h"),
       "source or JNI header changed during test")
    guard()
    (out / "complete.json").write_text(json.dumps({"status": "PASS", "synthetic_cases": len(CASES),
        "scope": "literal production C, fake VM/publication only; no Android or HotSpot execution"}, indent=2) + "\n")
    print(f"JVM exit ownership fake-host regression: {len(CASES)} cases PASS")


if __name__ == "__main__":
    main()
