#!/usr/bin/env python3
"""Collects built openbridge dynamic modules and writes a CDN-ready manifest.

Run after:
    ./gradlew :openbridge-display:buildDynamicModule \
              :openbridge-sensors:buildDynamicModule \
              :openbridge-input:buildDynamicModule
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

MODULES = [
    {
        "id": "display",
        "version": "1.0.0",
        "entry": "io.opencore.openbridge.display.DisplayModule",
        "capabilities": ["display"],
        "jar": "openbridge-display/build/outputs/openbridge/openbridge-display-1.0.0.jar",
    },
    {
        "id": "sensors",
        "version": "1.1.0",
        "entry": "io.opencore.openbridge.sensors.SensorsModule",
        "capabilities": ["sensors"],
        "jar": "openbridge-sensors/build/outputs/openbridge/openbridge-sensors-1.1.0.jar",
    },
    {
        "id": "input",
        "version": "1.0.0",
        "entry": "io.opencore.openbridge.input.InputModule",
        "capabilities": ["input"],
        "jar": "openbridge-input/build/outputs/openbridge/openbridge-input-1.0.0.jar",
    },
    {
        "id": "audio",
        "version": "1.0.0",
        "entry": "io.opencore.openbridge.audio.AudioModule",
        "capabilities": ["audio"],
        "jar": "openbridge-audio/build/outputs/openbridge/openbridge-audio-1.0.0.jar",
    },
    {
        "id": "camera",
        "version": "1.0.0",
        "entry": "io.opencore.openbridge.camera.CameraModule",
        "capabilities": ["camera"],
        "jar": "openbridge-camera/build/outputs/openbridge/openbridge-camera-1.0.0.jar",
    },
]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=str(ROOT / "build" / "openbridge-dist"))
    args = parser.parse_args()
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)

    modules = []
    for module in MODULES:
        source = ROOT / module["jar"]
        if not source.is_file():
            raise SystemExit(
                f"missing {source}; run :{module['jar'].split('/')[0]}:buildDynamicModule first"
            )
        target = out_dir / source.name
        shutil.copyfile(source, target)
        data = target.read_bytes()
        artifact = {
            "kind": "dex",
            "path": source.name,
            "sha256": hashlib.sha256(data).hexdigest(),
            "size": len(data),
        }
        modules.append(
            {
                "id": module["id"],
                "version": module["version"],
                "entry": module["entry"],
                "capabilities": module["capabilities"],
                "permissions": [],
                "artifacts": [artifact],
            }
        )

    manifest = {"format": 1, "api": 1, "modules": modules}
    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(manifest_path)
    for module in modules:
        print(f"  {module['id']}@{module['version']}: {module['artifacts'][0]['path']} ({module['artifacts'][0]['size']} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
