#!/usr/bin/env python3
"""Check coherent dimensions and GLFW/SDL behavior on Linux (no Android/GPU)."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from benchmark_surface_wait import FLAGS, ROOT, STUBS


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--surface-only", action="store_true",
                        help="skip window API integration when EGL/Vulkan headers are unavailable")
    args = parser.parse_args()
    jdk = os.environ.get("JAVA_HOME")
    if not jdk and (javac := shutil.which("javac")):
        jdk = str(Path(javac).resolve().parents[1])
    if not jdk or not (Path(jdk) / "include/jni.h").is_file():
        parser.error("set JAVA_HOME to a JDK with include/jni.h")
    native = ROOT / "native"
    jni = Path(jdk) / "include"
    common = [os.environ.get("CC", "gcc"), *FLAGS, "-include", str(STUBS / "pthread_compat.h"),
              f"-I{STUBS}", f"-I{jni}", f"-I{jni / 'linux'}", f"-I{native}",
              str(STUBS / "platform.c"), str(native / "surface_bridge.c")]
    cases = [("surface_size_host", ["-Wl,--wrap=pthread_mutex_lock,--wrap=pthread_mutex_unlock"]),
             ("surface_wait_host", [])]
    if not args.surface_only:
        cases.append(("surface_size_callbacks", [str(native / "opencore_glfw.c"), str(native / "opencore_sdl.c")]))
    with tempfile.TemporaryDirectory(prefix="opencore-size-") as work:
        for case, extra in cases:
            binary = Path(work) / case
            subprocess.run([*common, str(native / "tests" / f"{case}.c"), *extra, "-o", str(binary)], check=True)
            subprocess.run([str(binary)], check=True, timeout=30)


if __name__ == "__main__":
    main()
