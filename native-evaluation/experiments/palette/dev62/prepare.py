#!/usr/bin/env python3
"""Prepare three independent, source-pinned probes. Downloads four named text files only.
Does not execute downloads or run Cargo or upstream scripts. For a disconnected
machine, copy these four files from a checkout of the exact pin into upstream/,
then use --offline. Requires system patch only for applying the included patches.
"""
import argparse
import concurrent.futures
import hashlib
from pathlib import Path
import shutil
import tempfile
import subprocess
import urllib.request

PIN = "97dd36553a67cbd7af3038603464f7725b9efaa0"
BASE = "https://raw.githubusercontent.com/starling-client/starling/" + PIN + "/"
BLOBS = {
    "LICENSE": "e959a076e9fa4b8c1fcf990b2253a935da5bb5f4",
    "THIRD_PARTY_NOTICES.md": "41447943ece1582ebb10722ef9e9c85cb4f6fe7d",
    "crates/horizon-core/src/paletted.rs": "8a6957ead1cc8411bbed8ace7f1a21d2c57de65d",
    "crates/horizon-core/src/storage.rs": "62e0ef8e01bd15b4b10919333766a0b828437d74",
}
ROOT = Path(__file__).resolve().parent
OUT = ROOT / "upstream"
def verify(item):
    name, expected = item
    path = OUT / name
    if path.exists():
        data = path.read_bytes()
    elif args.offline:
        raise RuntimeError("missing pinned source in offline mode: " + name)
    else:
        with urllib.request.urlopen(BASE + name, timeout=60) as response:
            data = response.read(300001)
    if len(data) > 300000:
        raise RuntimeError("unexpected length: " + name)
    data.decode("utf8")
    header = b"blob " + str(len(data)).encode("ascii") + b"\0"
    if hashlib.sha1(header + data).hexdigest() != expected:
        raise RuntimeError("source differs from expected Git blob: " + name)
    if not path.exists():
        path.parent.mkdir(exist_ok=True,parents=True)
        path.write_bytes(data)
if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--offline", action="store_true")
    args = ap.parse_args()
    list(concurrent.futures.ThreadPoolExecutor(4).map(verify, BLOBS.items()))
    for d, patch in [("candidate","uniform.patch"),("dense-candidate","dense.patch"),("prefix-candidate","prefix.patch")]:
        path = ROOT / d
        work = path / "paletted.rs"
        # Build patch product separately. Never overwrite a hand-modified existing candidate.
        with tempfile.TemporaryDirectory() as tmp:
            temp_src = Path(tmp)/"paletted.rs"
            shutil.copy2(OUT / "crates/horizon-core/src/paletted.rs",temp_src)
            subprocess.run(["patch","--batch","--forward","--fuzz=0",str(temp_src),str(path/patch)],check=True)
            data = temp_src.read_bytes()
        if work.exists() and work.read_bytes() != data:
            raise RuntimeError("candidate differs from supplied patch: " + str(work))
        work.write_bytes(data)
        for name in ("LICENSE","THIRD_PARTY_NOTICES.md"):
            shutil.copy2(OUT / name,path/name)
    print("Verified 4 text files; prepared 3 independent candidate modules.")
