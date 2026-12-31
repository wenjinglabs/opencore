#!/usr/bin/env python3
"""Provision the asset-free benchmark's exact verified x86_64 Linux toolchain.

Downloads only public official Rust/Google Android SDK tool packages, no game
inputs. Runs installers from checksum-verified Rust release archives locally.
Requires Python 3.11+, curl, unzip, tar, and JDK 21 (including compiler module).
Use a fresh or empty workspace-local destination; never run as root.
"""
import concurrent.futures
import hashlib
import json
from pathlib import Path
import argparse
import os
import platform
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parent
LOCK = json.loads((ROOT / "toolchain-lock.json").read_text())
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--output", type=Path, required=True)
a = ap.parse_args()
if platform.system() != "Linux" or platform.machine() != "x86_64":
    raise SystemExit("Pinned host is Linux x86_64")
out = a.output.resolve()
out.mkdir(parents=True, exist_ok=True)
if any(out.iterdir()):
    raise SystemExit("Use a new or empty destination")
download = out / "download"
download.mkdir()
sdk = out / "sdk"
sdk.mkdir()
unpacked = out / "unpacked"
unpacked.mkdir()

def fetch(entry):
    name = entry["artifact"]
    assert Path(name).name == name
    if name.endswith(".zip"):
        url = "https://dl.google.com/android/repository/" + name
    else:
        url = "https://static.rust-lang.org/dist/2026-07-09/" + name
    file = download / name
    subprocess.run(["curl", "-fsSL", "--retry", "2", "--max-time", "600",
                    "--max-filesize", str(entry["bytes"]), url, "-o", str(file)], check=True)
    with file.open("rb") as fd:
        digest = hashlib.file_digest(fd, "sha256").hexdigest()
    if file.stat().st_size != entry["bytes"] or digest != entry["sha256"]:
        raise RuntimeError(f"Archive mismatch: {name}")
    print(f"Verified {name}", flush=True)
    return file

# Downloads are verified before extracting, installers are run sequentially.
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as executor:
    files = list(executor.map(fetch, LOCK["artifacts"]))
for file in files:
    if file.name.startswith("platform-"):
        with zipfile.ZipFile(file) as z:
            name = next(n for n in z.namelist() if n.count("/") == 1 and n.endswith("/android.jar"))
            (sdk / "android.jar").write_bytes(z.read(name))
    elif file.name.startswith("android-ndk"):
        dest = sdk / "ndk-extracted"
        subprocess.run(["unzip", "-q", str(file), "*/toolchains/llvm/prebuilt/linux-x86_64/*", "-d", str(dest)], check=True)
        (sdk / "ndk").symlink_to(os.path.relpath(next(dest.iterdir()), sdk))
    elif file.name.startswith("build-tools"):
        dest = sdk / "build-extracted"
        subprocess.run(["unzip", "-q", str(file), "-d", str(dest)], check=True)
        (sdk / "build-tools").symlink_to(os.path.relpath(next(dest.iterdir()), sdk))
for file in files:
    if file.name.endswith(".tar.xz"):
        subprocess.run(["tar", "xJf", str(file), "-C", str(unpacked)], check=True)
        install = unpacked / file.name[:-7] / "install.sh"
        subprocess.run([str(install), "--prefix=" + str(out / "rust"), "--disable-ldconfig"], check=True)
javac = out / "javac"
javac.write_text('#!/bin/sh\nexec java -m jdk.compiler/com.sun.tools.javac.Main "$@"\n')
javac.chmod(0o755)
subprocess.run([str(javac), "-version"], check=True)
subprocess.run([str(out / "rust/bin/rustc"), "--version"], check=True)
print(f"Verified toolchain ready: {out}. No game assets downloaded.")
