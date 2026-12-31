#!/usr/bin/env python3
"""Verify four pinned text inputs and prepare six isolated queue variants."""
from pathlib import Path
import argparse
import hashlib
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent
PIN = "97dd36553a67cbd7af3038603464f7725b9efaa0"
BASE = f"https://raw.githubusercontent.com/starling-client/starling/{PIN}/"
FILES = {
    "crates/horizon-client-render/src/streaming.rs": "313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48",
    "crates/horizon-client-render/src/streaming/queue_census.rs": "e749731ca3a17695fd16526beb9be26b1779f5549d8796d65335e161cc57a879",
    "LICENSE": "b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df",
    "THIRD_PARTY_NOTICES.md": "7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a",
}


def checked(data, sha, label):
    if hashlib.sha256(data).hexdigest() != sha:
        raise RuntimeError(f"Unexpected SHA256 for {label}")
    data.decode("utf-8")
    return data


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--output", required=True, type=Path)
    ap.add_argument("--offline-source", type=Path, help="four pinned files by basename")
    a = ap.parse_args()
    out = a.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise RuntimeError("Output must be empty")
    base = out / "base"
    base.mkdir()
    for name, sha in FILES.items():
        short = Path(name).name
        if a.offline_source:
            b = (a.offline_source / short).read_bytes()
        else:
            with urllib.request.urlopen(BASE + name, timeout=60) as response:
                b = response.read(300001)
        if len(b) > 300000:
            raise RuntimeError(f"Unexpected size for {name}")
        (base / short).write_bytes(checked(b, sha, name))
    # Each patch starts from the same source, never from another candidate.
    for variant, file, patch_sha, candidate_sha in (
        ("prune", "stale/prune.patch", "148711eba7954d618bba75ce3034d8447efa6792c5cbd3253ccd0554160877a6", "44a4148e65d863ec5e471b226877f9f10dd6069b929c90ce124e756a4caa1275"),
        ("preflight", "stale/preflight.patch", "14255ea915b84726df61edcd21e6585031abb1d58f20010d8934f4797bb44544", "58d0d84b8782fb93ac90ad96450920d7c4d2090617fee1f467df50ec50d0b978"),
        ("debt", "stale/debt.patch", "2ca7231e871b5e3fe1f296c854007dd9aa7b6f89fbcbf7b95f69d3b26dd3d8d1", "312ccb159b0b1c417d03cbdd29de3a3e5670b56754f9c2a42972d54ea23a42fc"),
        ("census", "census/census.patch", "6d50e8ccb32f0527d345e530a47afee2e9daf28372dbce443d011da996336a3f", "cf333b2551d7903ba0591ee43a221d4fb38633d43477d72014c89a178fa5dda6"),
        ("abort", "abort/abort_retirement.patch", "c1fbc52448c7825262743e008fbf7863be246799ad3da3c74d84626c00ada798", "8b3921c88f3e2c774c46fbdf70a6a4e20cfbf97de85ce4f78bc1c8c4c245a318"),
        ("unload", "unload/unload_retire.patch", "8cf29918e2ac34f2a814871675cffcf7d60879175993ebe013402b34686a7379", "c2b22ef4b6c72007536f3aadaf3344dc69dc70ebcfdfef45afa0e3b2cfb1d9cd"),
    ):
        dest = out / (variant + ".rs")
        dest.write_bytes((base / "streaming.rs").read_bytes())
        patch = checked((ROOT / file).read_bytes(), patch_sha, file)
        subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", str(dest)], input=patch, check=True)
        checked(dest.read_bytes(), candidate_sha, variant)
    print("4 source/license inputs and all six isolated patches verified.")


if __name__ == "__main__":
    main()
