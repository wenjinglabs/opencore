#!/usr/bin/env python3
"""Review locked Rust license expressions, check source origins and package notices.

Default mode never writes to the checkout. --write updates the reviewed asset
after a dependency change. No network or third-party Python packages required
once Cargo's locked sources are cached.
"""
from collections import defaultdict
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
ASSET = ROOT / "opencore/src/main/assets/opencore/THIRD_PARTY_NOTICES.txt"
SINGLE = {"Apache-2.0", "MIT", "ISC", "BSD-3-Clause", "Unicode-3.0", "Zlib",
          "CDLA-Permissive-2.0"}
# Match full reviewed expressions. Splitting on OR alone can silently drop
# mandatory conditions, e.g. (MIT OR Apache-2.0) AND Unicode-3.0.
CHOICES = {
    "MIT OR Apache-2.0": "Apache-2.0",
    "Apache-2.0 OR MIT": "Apache-2.0",
    "Apache-2.0 OR ISC OR MIT": "Apache-2.0",
    "MIT OR Apache-2.0 OR Zlib": "Apache-2.0",
    "Zlib OR Apache-2.0 OR MIT": "Apache-2.0",
    "MIT OR Apache-2.0 OR LGPL-2.1-or-later": "Apache-2.0",
    "Apache-2.0 OR BSL-1.0": "Apache-2.0",
    "CC0-1.0 OR MIT-0 OR Apache-2.0": "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT": "Apache-2.0",
    "Unlicense OR MIT": "MIT",
    "Apache-2.0 AND ISC": "Apache-2.0 AND ISC",
    "(MIT OR Apache-2.0) AND Unicode-3.0": "Apache-2.0 AND Unicode-3.0",
}
LEGACY = {"MIT/Apache-2.0", "Apache-2.0/MIT", "Apache-2.0 / MIT", "Unlicense/MIT"}
SOURCE = re.compile(r"(?:\b(?:com[./](?:tungsten|movtery)|org[./]jackhuang|net[./]kdt[./]pojavlaunch)(?:[./]|\b)"
                    r"|\b(?:FoldCraftLauncher|PojavLauncher|FCL-Team)\b"
                    r"|SPDX-License-Identifier:.*\b(?:A?GPL|LGPL|SSPL|EUPL|MPL)\b"
                    r"|GNU (?:LESSER |AFFERO )?GENERAL PUBLIC LICENSE)", re.I)


def select(expression):
    if expression in SINGLE:
        return expression
    if expression in LEGACY:
        expression = re.sub(r"\s*/\s*", " OR ", expression)
    if expression not in CHOICES:
        raise ValueError(f"Unreviewed license expression {expression!r}")
    return CHOICES[expression]


def check_source():
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT
    ).decode("utf-8").split("\0")
    for name in files:
        path = ROOT / name
        if not path.is_file():
            continue
        if path.suffix.lower() in {".so", ".jar", ".aar", ".dex", ".apk", ".a", ".zip", ".xz", ".gz", ".tar", ".class", ".o", ".dylib", ".dll"}:
            if name != "gradle/wrapper/gradle-wrapper.jar":
                raise ValueError(f"Unexpected prebuilt file {name}")
        if path.suffix.lower() in {".kt", ".java", ".rs", ".c", ".h", ".cpp", ".kts", ".xml", ".cmake", ".cc", ".hpp", ".gradle", ".toml"}:
            if SOURCE.search(path.read_text(encoding="utf-8")):
                raise ValueError(f"Review source or license markers in {name}")


def clean(path):
    return "\n".join(line.rstrip() for line in path.read_text(encoding="utf-8").strip().splitlines())


def notices(meta):
    sections = defaultdict(list)
    rows = []
    for pkg in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
        label = f'{pkg["name"]} {pkg["version"]}'
        try:
            choice = select(pkg.get("license"))
        except ValueError as exc:
            raise ValueError(f"{label}: {exc}") from exc
        folder = Path(pkg["manifest_path"]).parent
        if not pkg["source"]:
            if not (ROOT / "rust") in folder.resolve().parents or choice != "Apache-2.0":
                raise ValueError(f"Unexpected local package {label}")
            continue
        if pkg["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Unreviewed package origin for {label}")
        rows.append(f"{label}  {choice}")
        # Preserve copyright and notice files, including combined licenses.
        found = False
        for file in sorted(folder.iterdir()):
            name = file.name.lower()
            if not file.is_file() or not name.startswith(("license", "notice", "copyright", "copying")):
                continue
            if name.startswith("license-") and any(s in name for s in
                    ("-apache", "-cc0", "-mit0", "-boost")):
                continue
            if name.startswith("license-mit") and choice != "MIT":
                continue
            text = clean(file)
            if text and label not in sections[text]:
                sections[text].append(label)
            found |= bool(text) and name.startswith("license")
        if choice != "Apache-2.0" and not found:
            raise ValueError(f"Review missing license text for {label}")
    header = [
        "OpenCore · Apache-2.0", "",
        "Locked Rust dependencies (including build, development and platform-specific packages)",
        "Package sources: https://crates.io/crates/<name>/<version>", "",
        *rows, "", "OpenCore and Apache-2.0 components", clean(ROOT / "LICENSE"),
        "", "GLFW headers", clean(ROOT / "native/third_party/glfw/LICENSE.md"),
    ]
    for text, packages in sections.items():
        header.extend(("", " · ".join(packages), text))
    return "\n".join(header) + "\n"


def main():
    if sys.argv[1:] not in ([], ["--write"]):
        raise SystemExit("usage: audit_licenses.py [--write]")
    check_source()
    data = subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1"],
                                   cwd=ROOT / "rust")
    metadata = json.loads(data)
    expected = notices(metadata)
    if "--write" in sys.argv:
        ASSET.parent.mkdir(parents=True, exist_ok=True)
        ASSET.write_bytes(expected.encode("utf-8"))
    elif not ASSET.is_file() or ASSET.read_text(encoding="utf-8") != expected:
        raise ValueError("Review the updated dependencies, then run scripts/audit_licenses.py --write")
    print(f"Reviewed {len(metadata['packages'])} locked packages and verified the AAR notice asset")


if __name__ == "__main__":
    main()
