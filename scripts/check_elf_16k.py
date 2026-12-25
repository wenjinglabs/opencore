#!/usr/bin/env python3
"""Checks that every ELF shared library in the given files/archives is 16 KB aligned.

Used for Android 15+ 16 KB page-size readiness (PT_LOAD p_align >= 0x4000).
Supports .so files, directories, .apk/.aar/.zip archives and .tar.xz tarballs.
"""

from __future__ import annotations

import io
import os
import struct
import sys
import tarfile
import zipfile


def elf_load_alignments(data: bytes) -> list[int] | None:
    if len(data) < 52 or data[:4] != b"\x7fELF":
        return None
    elf_class = data[4]
    little = data[5] == 1
    endian = "<" if little else ">"
    if elf_class == 2:
        phoff = struct.unpack_from(endian + "Q", data, 32)[0]
        phentsize = struct.unpack_from(endian + "H", data, 54)[0]
        phnum = struct.unpack_from(endian + "H", data, 56)[0]
        align_offset = 48
    elif elf_class == 1:
        phoff = struct.unpack_from(endian + "I", data, 28)[0]
        phentsize = struct.unpack_from(endian + "H", data, 42)[0]
        phnum = struct.unpack_from(endian + "H", data, 44)[0]
        align_offset = 28
    else:
        return []
    aligns = []
    for index in range(phnum):
        offset = phoff + index * phentsize
        if offset + align_offset + 8 > len(data):
            break
        p_type = struct.unpack_from(endian + "I", data, offset)[0]
        if p_type != 1:
            continue
        if elf_class == 2:
            align = struct.unpack_from(endian + "Q", data, offset + align_offset)[0]
        else:
            align = struct.unpack_from(endian + "I", data, offset + align_offset)[0]
        aligns.append(align)
    return aligns


def check_blob(label: str, data: bytes, problems: list[str], results: list[tuple[str, list[int]]]) -> None:
    aligns = elf_load_alignments(data)
    if aligns is None:
        return
    results.append((label, aligns))
    if not aligns or any(align < 0x4000 for align in aligns):
        problems.append(f"{label}: LOAD align {[hex(a) for a in aligns]}")


def scan_path(path: str, problems: list[str], results: list[tuple[str, list[int]]]) -> None:
    if os.path.isdir(path):
        for root, _dirs, files in os.walk(path):
            for name in files:
                scan_path(os.path.join(root, name), problems, results)
        return
    lower = path.lower()
    if lower.endswith((".apk", ".aar", ".zip")):
        with zipfile.ZipFile(path) as archive:
            for name in archive.namelist():
                if name.endswith(".so") or ".so." in os.path.basename(name):
                    check_blob(f"{path}!{name}", archive.read(name), problems, results)
        return
    if lower.endswith((".tar.xz", ".tar.gz", ".tgz", ".tar")):
        with tarfile.open(path, "r:*") as archive:
            for member in archive:
                if not member.isfile():
                    continue
                base = os.path.basename(member.name)
                if member.name.endswith(".so") or ".so." in base:
                    body = archive.extractfile(member).read()
                    check_blob(f"{path}!{member.name}", body, problems, results)
        return
    with open(path, "rb") as handle:
        data = handle.read()
    check_blob(path, data, problems, results)


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: check_elf_16k.py <file-or-dir> [...]", file=sys.stderr)
        return 2
    problems: list[str] = []
    results: list[tuple[str, list[int]]] = []
    for path in sys.argv[1:]:
        scan_path(path, problems, results)
    print(f"checked {len(results)} ELF libraries; 16 KB aligned: {len(results) - len(problems)}, non-aligned: {len(problems)}")
    for label, aligns in results[:20]:
        status = "OK" if aligns and all(a >= 0x4000 for a in aligns) else "BAD"
        print(f"  {status} {label}: LOAD={','.join(hex(a) for a in aligns)}")
    if len(results) > 20:
        print(f"  ... {len(results) - 20} more entries")
    for problem in problems:
        print(f"  BAD {problem}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
