#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Assemble known ELF leaves and build standalone differential checks for Linux."""

import argparse
import os
from pathlib import Path
import struct
import subprocess


HERE = Path(__file__).resolve().parent
TARGETS = {"x64": ("x86_64-linux-musl", 62), "arm64": ("aarch64-linux-musl", 183)}
OPERATORS = {"add": "+", "sub": "-", "mul": "*", "xor": "^", "and": "&", "or": "|"}


def programs():
    # Integer entries denote a rotate-right amount. Keep the first case stable.
    yield ("add", "xor", "mul", 17, "sub")
    yield ()
    for op in OPERATORS:
        yield (op,)
    for n in range(64):
        yield (n,)
    for n in (1, 7, 16, 32, 47, 63):
        yield ("xor", "add", n, "and", "sub", 64 - n, "mul")
        yield (n, "or", "mul", "sub", 13, "add", "xor")
        yield ("and", n, "or", 5, "xor", "add", "mul", 63)
        yield ("sub", "mul", "xor", n, "add", "and", 3, "or")


CASES = list(programs())


def assembly(isa):
    lines = [".text"]
    for index, ops in enumerate(CASES):
        name = f"leaf_{index}"
        lines.extend([".p2align 4", f".globl {name}", f".type {name},%function", name + ":"])
        if isa == "x64":
            lines.append("movq %rdi, %rax")
            for op in ops:
                if isinstance(op, int):
                    lines.append(f"rorq ${op}, %rax")
                else:
                    mnemonic = "imul" if op == "mul" else op
                    lines.append(f"{mnemonic}q %rsi, %rax")
        else:
            for op in ops:
                if isinstance(op, int):
                    lines.append(f"ror x0, x0, #{op}")
                else:
                    mnemonic = {"or": "orr", "xor": "eor"}.get(op, op)
                    lines.append(f"{mnemonic} x0, x0, x1")
        lines.extend(["ret", f".size {name}, .-{name}"])
    return "\n".join(lines) + "\n"


def extract(data, machine):
    """Read only the ELF64 little-endian shared objects assembled by this script."""
    def read(fmt, offset):
        return struct.unpack_from("<" + fmt, data, offset)

    if data[:6] != b"\x7fELF\x02\x01" or read("HH", 16) != (3, machine):
        raise ValueError("unexpected fixture format or architecture")
    start, = read("Q", 40)
    stride, count = read("HH", 58)
    sections = [read("IIQQQQIIQQ", start + i * stride) for i in range(count)]
    functions = {}
    for _, kind, _, _, offset, size, link, _, _, entry_size in sections:
        if kind in (4, 9, 19) and size:  # SHT_RELA, SHT_REL, SHT_RELR
            raise ValueError("fixture contains relocations")
        if kind != 11:  # SHT_DYNSYM
            continue
        strings = sections[link][4]
        for pos in range(offset, offset + size, entry_size):
            name_idx, info, _, section_idx, address, length = read("IBBHQQ", pos)
            if info & 15 != 2 or not section_idx:  # Defined STT_FUNC
                continue
            name_start = strings + name_idx
            name = data[name_start:data.index(0, name_start)].decode("ascii")
            _, _, flags, base, file_offset, extent, *_ = sections[section_idx]
            relative = address - base
            if not flags & 4 or relative < 0 or relative + length > extent or not length:
                raise ValueError(f"bad executable extent for {name}")
            begin = file_offset + relative
            functions[name] = data[begin:begin + length]
    return [functions[f"leaf_{i}"] for i in range(len(CASES))]


def translate(translator, source, target, originals):
    request = "".join(body.hex() + "\n" for body in originals[source])
    output = subprocess.check_output([translator, source], input=request, text=True)
    bodies = [bytes.fromhex(line) for line in output.splitlines()]
    if len(bodies) != len(CASES):
        raise ValueError(f"{source}: got {len(bodies)} translations, expected {len(CASES)}")
    for i, (actual, expected) in enumerate(zip(bodies, originals[target])):
        if actual != expected:
            raise ValueError(f"{source} -> {target} leaf_{i}: {actual.hex()} != {expected.hex()}")
    print(f"{source} -> {target}: {len(bodies)} exact matches to target assembly")
    return bodies


def embed(prefix, bodies):
    lines = [".text"]
    for i, body in enumerate(bodies):
        symbol = f"{prefix}_{i}"
        lines.extend([".p2align 4", f".globl {symbol}", symbol + ":",
                      ".byte " + ",".join(map(hex, body))])
    return "\n".join(lines) + "\n"


def reference():
    lines = ["#include <stdint.h>", "typedef uint64_t leaf(uint64_t, uint64_t);"]
    for prefix in ("native", "ob"):
        names = [f"{prefix}_{i}" for i in range(len(CASES))]
        lines.extend(f"extern leaf {name};" for name in names)
        lines.append(f"static leaf *const {prefix}_table[] = {{" + ", ".join(names) + "};")
    lines.extend(["static uint64_t expected(unsigned i, uint64_t x, uint64_t y) {",
                  "    switch (i) {"])
    for i, ops in enumerate(CASES):
        lines.append(f"    case {i}:")
        for op in ops:
            if isinstance(op, int):
                if op:  # Shifting by 64 would be undefined in C.
                    lines.append(f"        x = (x >> {op}) | (x << {64 - op});")
            else:
                lines.append(f"        x {OPERATORS[op]}= y;")
        lines.append("        return x;")
    return "\n".join(lines + ["    }", "    return 0;", "}"]) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--translator", required=True, type=Path, help="openbridge-isa binary")
    parser.add_argument("--zig", default=os.environ.get("ZIG", "zig"), help="Zig executable")
    parser.add_argument("--out", type=Path, default=HERE / "build", help="build directory")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)

    originals = {}
    for isa, (triple, machine) in TARGETS.items():
        source, fixture = out / f"{isa}.S", out / f"fixture-{isa}.so"
        source.write_text(assembly(isa))
        subprocess.run([args.zig, "cc", "-target", triple, "-nostdlib", "-shared", "-fPIC",
                        source, "-o", fixture], check=True)
        originals[isa] = extract(fixture.read_bytes(), machine)

    translated = {
        target: translate(args.translator.resolve(), source, target, originals)
        for source, target in (("x64", "arm64"), ("arm64", "x64"))
    }
    (out / "reference.h").write_text(reference())
    for target, bodies in translated.items():
        asm = out / f"test-{target}.S"
        asm.write_text(embed("native", originals[target]) + embed("ob", bodies))
        program = out / f"check-{target}"
        subprocess.run([args.zig, "cc", "-target", TARGETS[target][0], "-static", "-O2", "-s",
                        "-I", out, HERE / "check.c", asm, "-o", program], check=True)
        print(f"Built {program}")


if __name__ == "__main__":
    main()
