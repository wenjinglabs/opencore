#!/usr/bin/env python3
"""Prepare two independent patches on the already verified historical MIT source.

Run ../dev62/prepare.py first (only the four explicitly pinned text files);
or point --upstream at an existing prepared tree. This script is offline.
No game code outside the two reviewed Rust modules, assets or build scripts.
"""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
FILES = {
    "LICENSE": "b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df",
    "THIRD_PARTY_NOTICES.md": "7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a",
    "crates/horizon-core/src/paletted.rs": "23c7eebd1796b7255ba56d895341b9de62314f4fe6bb9838e42091a24597fbfc",
    "crates/horizon-core/src/storage.rs": "09f4ea9622d422285f430dc45ab81213cf2f8c3655df7d7f5d324095c0353b28",
}
VARIANTS = {
    "global": ("global/global.patch", "94ca088f19d94004d72e5ce72841393d092dd5a58ebfecc0d92cd1da6d478a7c",
               "c210feed7461f2a05e3bc1db62df4fea947584e0518b7549883ceca1785fbad1"),
    "scratch": ("scratch/scratch-v3.patch", "9ac250ec39435ca1c51c6e0744fbd1370ae4e3da7272ad3ec8cfd1b529e8fd23",
                "edc0e84cc181db218f08b8c0d782c0ec107f25c41fca284f57f0490ab24ecb19"),
}


def checked(path, digest):
    if not path.is_file() or path.is_symlink():
        raise ValueError(f"expected regular text file: {path.name}")
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"unexpected hash: {path.name}")
    data.decode("utf8")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--upstream", type=Path, default=HERE.parent / "dev62/upstream")
    p.add_argument("--out", type=Path, required=True, help="new output directory")
    a = p.parse_args()
    root = a.upstream.resolve(strict=True)
    for name, digest in FILES.items():
        checked(root / name, digest)
    for path, digest, _ in VARIANTS.values():
        checked(HERE / path, digest)
    if a.out.exists() or a.out.is_symlink():
        raise ValueError("use a new output directory")
    a.out.mkdir(parents=True)
    for name in ("base", *VARIANTS):
        d = a.out / name
        d.mkdir()
        for path in FILES:
            shutil.copyfile(root / path, d / Path(path).name)
        shutil.copyfile(HERE / "streaming/lib.rs", d / "lib.rs")
        if name in VARIANTS:
            patch, _, digest = VARIANTS[name]
            subprocess.run(["patch", "--batch", "--forward", "--fuzz=0",
                            str(d / "paletted.rs"), str(HERE / patch)], check=True)
            checked(d / "paletted.rs", digest)
    print("Prepared independent pinned base, global and scratch in", a.out)


if __name__ == "__main__":
    main()
