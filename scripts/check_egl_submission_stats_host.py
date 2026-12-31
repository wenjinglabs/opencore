#!/usr/bin/env python3
"""Deterministic actual EGL bridge host proof with authored platform stand-ins.
No Android/display/runtime timing. Requires existing Linux NDK and host JDK headers.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sanitize", action="store_true", help="ASan/UBSan correctness")
    parser.add_argument("--no-leak-check", action="store_true", help="only if LeakSanitizer unavailable in the environment")
    args = parser.parse_args()
    if args.no_leak_check and not args.sanitize:
        parser.error("--no-leak-check requires --sanitize")
    ndk_value = os.environ.get("ANDROID_NDK_HOME") or os.environ.get("ANDROID_NDK_ROOT")
    jdk_value = os.environ.get("JAVA_HOME")
    if not ndk_value or not jdk_value:
        parser.error("set ANDROID_NDK_HOME (or ANDROID_NDK_ROOT) and JAVA_HOME to existing local toolchains")
    ndk = Path(ndk_value) / "toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/include"
    jni = Path(jdk_value) / "include"
    required = ["EGL/egl.h", "EGL/eglplatform.h", "GLES3/gl3.h", "GLES3/gl3platform.h", "KHR/khrplatform.h"]
    if not all((ndk / h).is_file() for h in required) or not (jni / "jni.h").is_file() or not (jni / "linux/jni_md.h").is_file():
        parser.error("local NDK EGL/GLES and host JDK JNI headers required; no downloads")
    source = ROOT / "native/tests/egl_submission_stats_host.c"
    stubs = ROOT / "native/tests/host_egl_stats_stubs"
    with tempfile.TemporaryDirectory(prefix="opencore-egl-stats-") as tmp:
        temp = Path(tmp)
        headers = temp / "include"
        for name in required:
            dst = headers / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ndk / name, dst)
        binary = temp / "egl_submission_stats_host"
        cmd = [os.environ.get("CC", "gcc"), "-std=c11", "-D_GNU_SOURCE", "-DANDROID", "-O2", "-Wall", "-Wextra", "-Werror", f"-I{stubs}", f"-I{headers}", f"-I{jni}", f"-I{jni / 'linux'}", str(source), "-Wl,--wrap=clock_gettime", "-Wl,--wrap=pthread_mutex_lock", "-pthread", "-ldl", "-lm"]
        if args.sanitize:
            cmd += ["-fsanitize=address,undefined", "-fno-omit-frame-pointer"]
        subprocess.run([*cmd, "-o", str(binary)], check=True)
        for toggle, enabled in [(None, False), ("", False), ("0", False), ("false", False), ("off", False), ("1", True), ("yes", True)]:
            env = os.environ.copy()
            if toggle is None:
                env.pop("OPENCORE_EGL_STATS", None)
            else:
                env["OPENCORE_EGL_STATS"] = toggle
            if args.sanitize:
                env["UBSAN_OPTIONS"] = "halt_on_error=1"
                if args.no_leak_check:
                    env["ASAN_OPTIONS"] = "detect_leaks=0"
            subprocess.run([str(binary), "enabled" if enabled else "disabled"], env=env, check=True, timeout=20)


if __name__ == "__main__":
    main()
