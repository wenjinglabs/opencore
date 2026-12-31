#!/usr/bin/env python3
"""Prepare isolated arena-source probes; no game, assets or upstream scripts."""
from pathlib import Path
import argparse
import hashlib
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent
PIN = "97dd36553a67cbd7af3038603464f7725b9efaa0"
BASE = f"https://raw.githubusercontent.com/starling-client/starling/{PIN}/"
FILES = {
    "crates/horizon-client-render/src/gfx/arena.rs": "347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47",
    "LICENSE": "b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df",
    "THIRD_PARTY_NOTICES.md": "7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a",
}


def checked(data, expected, label):
    if hashlib.sha256(data).hexdigest() != expected:
        raise RuntimeError(f"SHA256 mismatch for {label}")
    data.decode("utf-8")
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True, help="fresh or empty scratch directory")
    p.add_argument("--offline-source", type=Path, help="directory with the three pinned files by basename")
    args = p.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    if any(args.output.iterdir()):
        raise RuntimeError("Output directory must be empty")
    payloads = {}
    for name, sha in FILES.items():
        basename = Path(name).name
        if args.offline_source:
            data = (args.offline_source / basename).read_bytes()
        else:
            with urllib.request.urlopen(BASE + name, timeout=60) as response:
                data = response.read(250001)
        if len(data) > 250000:
            raise RuntimeError(f"Unexpected size for {name}")
        payloads[basename] = checked(data, sha, name)
        (args.output / basename).write_bytes(data)
    # Patches are independent: all start with the same exact historical source.
    for label, patch, patch_sha, candidate_sha in [
        ("growth", "growth/growth.patch", "e345d23e3eb89a4c393082b63f86feac3c268189888f4bb21f2bf18eca0edd70", "a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0"),
        ("freelist", "freelist/freelist.patch", "22ade37a58e98d6a22f975405a70b25b2625397b80cced838e0ef8da921839bc", "559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98"),
        ("spare", "spare/spare.patch", "023244b716e44a0a6134d1105d1c40eb5aae3db472ec034d8577d3688fa00f45", "391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897"),
    ]:
        data = checked((ROOT / patch).read_bytes(), patch_sha, patch)
        dst = args.output / (label + ".rs")
        dst.write_bytes(payloads["arena.rs"])
        subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", str(dst)], input=data, check=True)
        checked(dst.read_bytes(), candidate_sha, str(dst))
    print("Verified 3 pinned source/license files; applied 3 independent arena patches.")


if __name__ == "__main__":
    main()
