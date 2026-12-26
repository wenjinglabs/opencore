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
# AArch64 condition -> x86 jump and C predicate. Flipping the sign bit
# orders two's-complement values without converting out-of-range integers.
COMPARISONS = {
    "eq": ("je", "x == y"),
    "ne": ("jne", "x != y"),
    "lt": ("jl", "(x ^ sign) < (y ^ sign)"),
    "le": ("jle", "(x ^ sign) <= (y ^ sign)"),
    "gt": ("jg", "(x ^ sign) > (y ^ sign)"),
    "ge": ("jge", "(x ^ sign) >= (y ^ sign)"),
    "lo": ("jb", "x < y"),
    "ls": ("jbe", "x <= y"),
    "hi": ("ja", "x > y"),
    "hs": ("jae", "x >= y"),
}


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

    # Tuples are (condition or directive, local label). Let the assembler
    # choose x86 jump widths independently of the translator.
    end = ("label", "end")
    other = ("label", "other")
    body = ("xor", "add", 1, "sub") * 10  # 120 bytes on x86, including short ROR 1.
    span127 = body + (7, "add")
    span128 = body + (7, 13)
    for cc in COMPARISONS:
        yield ((cc, "other"), "xor", 7, ("jmp", "end"), other, "add", 1, end)
        yield ((cc, "end"), *span128, end)
    for cc in ("le", "ge", "ls", "hs"):  # Signed and unsigned min/max.
        yield ((cc, "end"), "mov", end)
    for span in (span127, span128):
        yield (("z", "end"), *span, end)
        yield (("nz", "end"), *span, end)
        yield (("lo", "other"), "mov", ("jmp", "end"), other, *span, end)

    # Nested decisions, including a test of the updated accumulator and
    # three distinct branches to the same return.
    yield (("z", "end"), ("lt", "other"), "sub", ("nz", "end"), "mov",
           ("jmp", "end"), other, "add", end)
    # The inner JMP grows from 2 to 5 bytes, taking the outer JG from
    # a prospective displacement of 125 + 2 to an actual 125 + 5.
    span125 = ("xor", "add", 1) * 13 + (7, 13)
    yield (("gt", "other"), *span125, ("jmp", "end"), other, *span128, end)


CASES = list(programs())
# Independent expected results for compiler_cases.c in symbol order.
COMPILED = [
    "x < y ? x : y", "x > y ? x : y",
    "(x ^ sign) < (y ^ sign) ? x : y", "(x ^ sign) > (y ^ sign) ? x : y",
    "x == 0 ? y : x", "x == y ? x : 0", "x == y ? 0 : x",
    "x < sign ? x : (~x + 1)",
]
COUNT = len(CASES) + len(COMPILED)


def control(isa, index, kind, name):
    target = f".L{index}_{name}"
    if kind == "label":
        return target + ":"
    if kind == "jmp":
        return f"jmp {target}" if isa == "x64" else f"b {target}"
    if kind in ("z", "nz"):
        if isa == "x64":
            return f"testq %rax, %rax\nj{kind} {target}"
        return f"cb{kind} x0, {target}"
    if isa == "x64":
        return f"cmpq %rsi, %rax\n{COMPARISONS[kind][0]} {target}"
    return f"cmp x0, x1\nb.{kind} {target}"


def assembly(isa):
    lines = [".text"]
    for index, ops in enumerate(CASES):
        name = f"leaf_{index}"
        lines.extend([".p2align 4", f".globl {name}", f".type {name},%function", name + ":"])
        if isa == "x64":
            lines.append("movq %rdi, %rax")
        for op in ops:
            if isinstance(op, tuple):
                lines.append(control(isa, index, *op))
            elif isinstance(op, int):
                lines.append(f"rorq ${op}, %rax" if isa == "x64" else f"ror x0, x0, #{op}")
            elif isa == "x64":
                mnemonic = "imul" if op == "mul" else op
                lines.append(f"{mnemonic}q %rsi, %rax")
            elif op == "mov":
                lines.append("mov x0, x1")
            else:
                mnemonic = {"or": "orr", "xor": "eor"}.get(op, op)
                lines.append(f"{mnemonic} x0, x0, x1")
        lines.extend(["ret", f".size {name}, .-{name}"])
    return "\n".join(lines) + "\n"


def extract(data, machine, count):
    """Read only the ELF64 little-endian shared objects assembled by this script."""
    def read(fmt, offset):
        return struct.unpack_from("<" + fmt, data, offset)

    if data[:6] != b"\x7fELF\x02\x01" or read("HH", 16) != (3, machine):
        raise ValueError("unexpected fixture format or architecture")
    start, = read("Q", 40)
    stride, section_count = read("HH", 58)
    sections = [read("IIQQQQIIQQ", start + i * stride) for i in range(section_count)]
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
    return [functions[f"leaf_{i}"] for i in range(count)]


def translate(translator, source, target, originals):
    request = "".join(body.hex() + "\n" for body in originals[source])
    output = subprocess.check_output([translator, source], input=request, text=True)
    bodies = [bytes.fromhex(line) for line in output.splitlines()]
    if len(bodies) != COUNT:
        raise ValueError(f"{source}: got {len(bodies)} translations, expected {COUNT}")
    for i, (actual, expected) in enumerate(zip(bodies, originals[target])):
        if actual != expected:
            raise ValueError(f"{source} -> {target} leaf_{i}: {actual.hex()} != {expected.hex()}")
    print(f"{source} -> {target}: {len(bodies)} exact matches ({len(CASES)} assembly, {len(COMPILED)} compiled C)")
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
        names = [f"{prefix}_{i}" for i in range(COUNT)]
        lines.extend(f"extern leaf {name};" for name in names)
        lines.append(f"static leaf *const {prefix}_table[] = {{" + ", ".join(names) + "};")
    lines.extend(["static uint64_t expected(unsigned i, uint64_t x, uint64_t y) {",
                  "    const uint64_t sign = UINT64_C(1) << 63;",
                  "    switch (i) {"])
    for i, ops in enumerate(CASES):
        lines.append(f"    case {i}:")
        for op in ops:
            if isinstance(op, tuple):
                kind, name = op
                label = f"L{i}_{name}"
                if kind == "label":
                    lines.append(f"    {label}:")
                elif kind == "jmp":
                    lines.append(f"        goto {label};")
                else:
                    if kind in ("z", "nz"):
                        predicate = "x == 0" if kind == "z" else "x != 0"
                    else:
                        predicate = COMPARISONS[kind][1]
                    lines.append(f"        if ({predicate}) goto {label};")
            elif op == "mov":
                lines.append("        x = y;")
            elif isinstance(op, int):
                if op:  # Shifting by 64 would be undefined in C.
                    lines.append(f"        x = (x >> {op}) | (x << {64 - op});")
            else:
                lines.append(f"        x {OPERATORS[op]}= y;")
        lines.append("        return x;")
    for i, expression in enumerate(COMPILED, start=len(CASES)):
        lines.append(f"    case {i}: return {expression};")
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
        originals[isa] = extract(fixture.read_bytes(), machine, len(CASES))
        compiled = out / f"compiler-{isa}.so"
        subprocess.run([args.zig, "cc", "-target", triple, "-O2", "-nostdlib", "-shared",
                        "-fPIC", "-ffreestanding", "-fno-stack-protector", "-fomit-frame-pointer",
                        "-g0", HERE / "compiler_cases.c", "-o", compiled], check=True)
        originals[isa].extend(extract(compiled.read_bytes(), machine, len(COMPILED)))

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
