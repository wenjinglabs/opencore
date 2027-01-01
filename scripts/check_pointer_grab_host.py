#!/usr/bin/env python3
"""Reproduce the literal pointer-grab C regression on Linux x86_64.

Existing local NDK r27c and Debian-style host GCC/libc development tools only.
No Android runtime, JVM, game, EGL device, download, or timing measurement.
"""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
HEADERS = {
    "jni.h": "5df9074457c041b372f2c68ff646d6e8600cd673a223885e8df21c44c94ec667",
    "EGL/egl.h": "89a38c22f8a724d5437be132a76647cc604025a2d4c9673d357677b2c148e317",
    "EGL/eglplatform.h": "31840817ded84eb6937dd5abd1fe41fc758fa6fd36aec74c964c0f7b6a3a0088",
    "GLES3/gl3.h": "6c780120a8448b0f5f31b175e7dc2ed73b31400fc46d431c7513380095cf0ffe",
    "GLES3/gl3platform.h": "b4595aafef1eb9b4705cf8a69e29aadb8eb8e3dd3baf8b34ab702c9174dcb549",
    "KHR/khrplatform.h": "c0c4d12cbb14161c88509b3d7a853730da6ea5a68592ca613668428dd2381129",
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native-dir", type=Path, default=ROOT / "native",
                        help="existing trusted native/ source directory; defaults to this checkout")
    parser.add_argument("--expect-locked-baseline", action="store_true",
                        help="select the old mutex-query expectation for a separate older native/ tree")
    args = parser.parse_args()
    ndk_value = os.environ.get("ANDROID_NDK_HOME") or os.environ.get("ANDROID_NDK_ROOT")
    if not ndk_value or platform.system() != "Linux" or platform.machine() != "x86_64":
        parser.error("Linux x86_64 and existing ANDROID_NDK_HOME (or ANDROID_NDK_ROOT) required")
    ndk = Path(ndk_value).resolve(strict=True)
    if "Pkg.Revision = 27.0.12077973" not in (ndk / "source.properties").read_text().splitlines():
        parser.error("use the existing NDK r27c (27.0.12077973), not a substitute")
    tc = ndk / "toolchains/llvm/prebuilt/linux-x86_64"
    native = args.native_dir.resolve(strict=True)
    selected = native / "egl_glfw_bridge.c"
    if not all((native / n).is_file() for n in ("egl_glfw_bridge.c", "opencore_bridge.h", "frame_load.h")):
        parser.error("selected native source tree missing required files")
    if not all(p.is_dir() for p in (tc / "lib/clang/18/include", Path("/usr/include/x86_64-linux-gnu"),
                                    Path("/usr/include"))):
        parser.error("local NDK Clang 18 and Debian-style host libc headers required")
    if not (tc / "bin/clang").is_file() or not Path("/usr/bin/ld").is_file():
        parser.error("local NDK clang and system linker required")
    fixture = ROOT / "native/tests/pointer_grab_host.c"
    stubs = ROOT / "native/tests/host_surface_stubs"
    log_stub = ROOT / "native/tests/host_egl_stats_stubs/android/log.h"
    expected = int(not args.expect_locked_baseline)
    with tempfile.TemporaryDirectory(prefix="opencore-pointer-grab-") as tmp:
        work = Path(tmp)
        include = work / "include"
        for name, digest in HEADERS.items():
            raw = (tc / "sysroot/usr/include" / name).read_bytes()
            if sha(raw) != digest:
                raise RuntimeError("unexpected official NDK header: " + name)
            dst = include / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(raw)
        (include / "android").mkdir()
        shutil.copyfile(log_stub, include / "android/log.h")
        # Only a declaration is added to the existing host test stub.
        # Unused actual EGL/Android functions are discarded by --gc-sections.
        window = (stubs / "android/native_window.h").read_bytes()
        marker = b"#endif\n"
        if window.count(marker) != 1 or not window.endswith(marker):
            raise RuntimeError("host test window-header layout changed")
        declaration = (b"int32_t ANativeWindow_setBuffersGeometry("
                       b"ANativeWindow *, int32_t, int32_t, int32_t);\n")
        (include / "android/native_window.h").write_bytes(window[:-len(marker)] + declaration + marker)
        binary = work / "pointer_grab_host"
        cmd = [
            str(tc / "bin/clang"), "--target=x86_64-linux-gnu", "--gcc-toolchain=/usr", "--sysroot=/",
            "-nostdinc", "-isystem", str(tc / "lib/clang/18/include"),
            "-isystem", "/usr/include/x86_64-linux-gnu", "-isystem", "/usr/include",
            "-std=gnu11", "-O2", "-Wall", "-Wextra", "-Werror", "-D_GNU_SOURCE", "-DANDROID",
            "-UNDEBUG", "-finput-charset=UTF-8", "-pthread", "-ffunction-sections", "-fdata-sections",
            "-I" + str(include), "-I" + str(native), "-I" + str(stubs),
            "--ld-path=/usr/bin/ld", "-fPIE", "-pie", "-DOC_EXPECT_ATOMIC=" + str(expected),
            str(fixture), "-Wl,--gc-sections,--wrap=pthread_mutex_lock,--wrap=pthread_mutex_unlock",
            "-ldl", "-lm", "-o", str(binary),
        ]
        env = {"PATH": "/usr/bin:/bin", "LANG": "C", "LC_ALL": "C", "TZ": "UTC",
               "HOME": str(work), "TMPDIR": str(work)}
        before = sha(selected.read_bytes())
        subprocess.run(cmd, cwd=work, env=env, check=True, timeout=120, stdin=subprocess.DEVNULL)
        result = subprocess.run([str(binary)], cwd=work, env=env, check=True, timeout=30,
                                stdin=subprocess.DEVNULL, capture_output=True, text=True)
        if result.stderr or not result.stdout.splitlines() or result.stdout.splitlines()[-1] != (
                "DIRECT_COMPLETE," + str(expected) + ",0"):
            raise RuntimeError("unexpected direct regression output")
        if sha(selected.read_bytes()) != before:
            raise RuntimeError("selected production source changed during test")
        print(result.stdout, end="")


if __name__ == "__main__":
    main()
