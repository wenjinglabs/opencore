#!/usr/bin/env python3
"""Fetch or verify the seven pinned text inputs; prepare independent scheduler patches."""
from pathlib import Path
import argparse
import hashlib
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent
PIN = "97dd36553a67cbd7af3038603464f7725b9efaa0"
BASE = f"https://raw.githubusercontent.com/starling-client/starling/{PIN}/"
SRC = "crates/horizon-client-render/src/"
FILES = {
    SRC + "streaming.rs": "313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48",
    SRC + "streaming/bounded.rs": "779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71",
    SRC + "streaming/dynamic_emission.rs": "cb685071eeb9141d46b32b0e23aaf859ca622f473de28271c467b50a5547d8fd",
    SRC + "section_mask.rs": "032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c",
    SRC + "world.rs": "9e1e9f52ba81f71c77605252ea711ca567c06516c26e36361a8d6a968f3da360",
    "LICENSE": "b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df",
    "THIRD_PARTY_NOTICES.md": "7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a",
}


def checked(data, sha, label):
    if hashlib.sha256(data).hexdigest() != sha:
        raise RuntimeError(f"SHA256 mismatch for {label}")
    data.decode("utf-8")
    return data


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--output", type=Path, required=True)
    ap.add_argument("--offline-source", type=Path, help="seven files by basename")
    args = ap.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise RuntimeError("Output directory must be empty")
    base = out / "base"
    base.mkdir()
    for name, sha in FILES.items():
        short = Path(name).name
        if args.offline_source:
            data = (args.offline_source / short).read_bytes()
        else:
            with urllib.request.urlopen(BASE + name, timeout=60) as res:
                data = res.read(300001)
        if len(data) > 300000:
            raise RuntimeError(f"Unexpected file size: {name}")
        (base / short).write_bytes(checked(data, sha, name))
    for variant, file, patch_sha, stream_sha in (
        ("saturation", "saturation/saturation.patch", "c62016783a0674a1979072d8c4b3d895b4fa0398b99f9f94f296649b464d75b6", "29a14ac3f007d47158489a1f5a7afd9fcf5d6130df7804cb58eba1038d8fee31"),
        ("section-budget", "section-budget/section_budget.patch", "fa4ae31f4b3d7047e192d7cab4b4ebb1344a411681aa0ae58233b62e9410ab8d", "29194a9bfb1d8e6cdea62f580bf149a1d7d1b8cd6065d10d308bf5e0e72e9e42"),
        ("column-budget", "section-budget/column_budget.patch", "88db4b87525ce3e4bc2a2d4a8df1affc66a66c33dd904ab921139b7d2ef3841a", "61bc73a0067a54b4584a76a9d60e0b5bffe9322862229d35998d68b665195170"),
    ):
        dest = out / (variant + ".rs")
        dest.write_bytes((base / "streaming.rs").read_bytes())
        patch = checked((ROOT / file).read_bytes(), patch_sha, file)
        subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", str(dest)], input=patch, check=True)
        checked(dest.read_bytes(), stream_sha, variant)
    # Multi-file patch, in its own isolated directory. Never compound candidates.
    top = out / "topk"
    for file in (SRC + "streaming.rs", SRC + "streaming/bounded.rs"):
        target = top / file
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes((base / target.name).read_bytes())
    patch = checked((ROOT / "topk/topk.patch").read_bytes(), "3764eceedcae027aeec810359d70c79de3045b46b9d851f1164de53ea59be457", "topk.patch")
    subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1"], cwd=top, input=patch, check=True)
    checked((top / (SRC + "streaming.rs")).read_bytes(), "1ec816a41bfc229e497633cb4558a54470b72a74af76c3c2dd95630cb69906c8", "topk streaming")
    checked((top / (SRC + "streaming/bounded.rs")).read_bytes(), "92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed", "topk bounded")
    print("Seven source and license inputs verified; isolated candidates prepared.")


if __name__ == "__main__":
    main()
