#!/usr/bin/env python3
"""Static package gate for the original two-file content-only pilot, not a game test."""
import argparse
import hashlib
import json
from pathlib import Path
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent
FILES = ["horizon-mod.toml", "data/opencore_survival/recipe/paper_book.json"]


def validate():
    manifest = tomllib.loads((ROOT / FILES[0]).read_text(encoding="utf-8"))
    recipe = json.loads((ROOT / FILES[1]).read_text(encoding="utf-8"))
    if manifest != {"id": "opencore_survival", "name": "OpenCore Survival Pilot",
                    "version": "0.1.0", "api": "0.2", "side": "both",
                    "capabilities": ["registries"]}:
        raise ValueError("Unexpected pilot manifest")
    if recipe != {"type": "minecraft:crafting_shaped", "pattern": ["PPP"] * 3,
                  "key": {"P": "minecraft:paper"}, "result": {"id": "minecraft:book", "count": 1}}:
        raise ValueError("Unexpected pilot recipe")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True, help="new .hmod path; no overwrite")
    args = p.parse_args()
    validate()
    if args.output.suffix != ".hmod":
        raise ValueError("expected .hmod extension")
    with zipfile.ZipFile(args.output, "x", compression=zipfile.ZIP_STORED) as archive:
        for name in FILES:
            source = ROOT / name
            if not source.is_file() or source.is_symlink():
                raise ValueError("expected regular source")
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            archive.writestr(info, source.read_bytes())
    with zipfile.ZipFile(args.output) as archive:
        if archive.namelist() != FILES or archive.testzip() is not None:
            raise ValueError("package validation failed")
    print("Static manifest/recipe/ZIP check passed (NOT loaded by game)")
    print(hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
