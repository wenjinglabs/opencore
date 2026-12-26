#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Compare array-loop translations with assembled target code and build Linux checks."""

import argparse
import os
from pathlib import Path
import subprocess

from build import TARGETS, embed, extract


HERE = Path(__file__).resolve().parent


def programs():
    # Each entry gives a name followed by independent x86 and AArch64 bodies.
    # arrays.c specifies the expected results, including all writes.
    x, a = "movq (%rdi), %rcx\n", "ldr x4, [x0]\n"
    for name, xop, aop in (
        ("SUM", "addq", "add"), ("PRODUCT", "imulq", "mul"),
        ("DIFFERENCE", "subq", "sub"), ("ALL_BITS", "andq", "and"),
        ("ANY_BITS", "orq", "orr"), ("PARITY", "xorq", "eor"),
    ):
        yield name, x + f"{xop} %rcx, %rax", a + f"{aop} x3, x3, x4"
    yield "PREFIX", x + "addq %rcx, %rax\nmovq %rax, (%rdi)", \
        a + "add x3, x3, x4\nstr x3, [x0]"
    yield "MAP", x + "xorq %rdx, %rcx\nrorq $1, %rcx\nmovq %rcx, (%rdi)\naddq %rcx, %rax", \
        a + "eor x4, x4, x2\nror x4, x4, #1\nstr x4, [x0]\nadd x3, x3, x4"
    yield "LAST", "movq (%rdi), %rax", "ldr x3, [x0]"
    yield "FILL", x + "movq %rdx, (%rdi)\nxorq %rcx, %rax", \
        a + "str x2, [x0]\neor x3, x3, x4"
    yield "RELOAD", x + "addq %rax, %rcx\nmovq %rcx, (%rdi)\nmovq (%rdi), %rax\nxorq %rdx, %rax", \
        a + "add x4, x4, x3\nstr x4, [x0]\nldr x3, [x0]\neor x3, x3, x2"
    yield ("MIX",
           x + "movq %rax, %r8\nimulq %rcx, %r8\nsubq %rdx, %rcx\nrorq $63, %r8\n"
               "xorq %r8, %rcx\nmovq %rcx, %rax\nmovq %r8, (%rdi)",
           a + "mov x5, x3\nmul x5, x5, x4\nsub x4, x4, x2\nror x5, x5, #63\n"
               "eor x4, x4, x5\nmov x3, x4\nstr x5, [x0]")
    yield ("MASK",
           "movq %rdx, %rcx\nmovq (%rdi), %r8\norq %rax, %rcx\nandq %rcx, %r8\n"
           "addq %r8, %rax\nmovq %r8, (%rdi)",
           "mov x4, x2\nldr x5, [x0]\norr x4, x4, x3\nand x5, x5, x4\n"
           "add x3, x3, x5\nstr x5, [x0]")
    yield "SQUARE", x + "imulq %rcx, %rcx\nsubq %rcx, %rax", \
        a + "mul x4, x4, x4\nsub x3, x3, x4"

    # Keep all five x64 scratch registers live at once. Distinct rotates
    # make swapped and accidentally aliased registers visible to the oracle.
    xops, aops = [], []
    temps = ["%rcx", "%r8", "%r9", "%r10", "%r11"]
    for i, r in enumerate(temps):
        xops.extend([f"movq (%rdi), {r}", f"rorq ${i + 1}, {r}"])
        aops.extend([f"ldr x{i+4}, [x0]", f"ror x{i+4}, x{i+4}, #{i+1}"])
    for i, r in enumerate(temps):
        xops.append(f"{'add' if i % 2 == 0 else 'sub'}q {r}, %rax")
        aops.append(f"{'add' if i % 2 == 0 else 'sub'} x3, x3, x{i+4}")
    xops.append("movq %rax, (%rdi)")
    aops.append("str x3, [x0]")
    yield "LIVE_FIVE", "\n".join(xops), "\n".join(aops)

    # 111 bytes plus 7, 8 or 9 bytes. With the 9-byte short loop tail,
    # x86 needs zero, one or two rel32 branches respectively.
    long_x = x + "xorq %rcx, %rax\naddq %rdx, %rax\n" * 18
    long_a = a + "eor x3, x3, x4\nadd x3, x3, x2\n" * 18
    yield "SHORT", long_x + "addq %rcx, %rax\nrorq $7, %rax", \
        long_a + "add x3, x3, x4\nror x3, x3, #7"
    yield "FORWARD_NEAR", long_x + "imulq %rcx, %rax\nrorq $7, %rax", \
        long_a + "mul x3, x3, x4\nror x3, x3, #7"
    yield "BOTH_NEAR", long_x + "addq %rcx, %rax\nxorq %rdx, %rax\nrorq $1, %rax", \
        long_a + "add x3, x3, x4\neor x3, x3, x2\nror x3, x3, #1"
    for n in range(1, 64):
        yield f"ROR_{n}", x + f"xorq %rcx, %rax\nrorq ${n}, %rax", \
            a + f"eor x3, x3, x4\nror x3, x3, #{n}"


CASES = list(programs())


def assembly(isa):
    lines = [".text"]
    for i, (_, x64, arm64) in enumerate(CASES):
        name, loop, done = f"leaf_{i}", f".Lloop{i}", f".Ldone{i}"
        lines.extend([".p2align 4", f".globl {name}", f".type {name},%function", name + ":"])
        if isa == "x64":
            lines.extend(["movq %rdx, %rax", "testq %rsi, %rsi", f"je {done}",
                          loop + ":", x64, "addq $8, %rdi", "decq %rsi", f"jne {loop}",
                          done + ":", "ret"])
        else:
            lines.extend(["mov x3, x2", f"cbz x1, {done}", loop + ":", arm64,
                          "add x0, x0, #8", "subs x1, x1, #1", f"b.ne {loop}",
                          done + ":", "mov x0, x3", "ret"])
        lines.append(f".size {name}, .-{name}")
    return "\n".join(lines) + "\n"


def tables():
    lines = ["typedef uint64_t leaf(uint64_t *, size_t, uint64_t);"]
    for prefix in ("native", "ob"):
        lines.extend(f"extern leaf {prefix}_{i};" for i in range(len(CASES)))
    lines.append("enum operation {")
    lines.extend(f"    CASE_{name}," for name, _, _ in CASES)
    lines.append("};")
    lines.append("static const struct { const char *name; leaf *native, *ob; } cases[] = {")
    for i, (name, _, _) in enumerate(CASES):
        lines.append(f'    [CASE_{name}] = {{"{name}", native_{i}, ob_{i}}},')
    return "\n".join(lines + ["};"]) + "\n"


def translate(translator, source, target, originals):
    request = "".join(body.hex() + "\n" for body in originals[source])
    output = subprocess.check_output([translator, source + "-array"], input=request, text=True)
    bodies = [bytes.fromhex(line) for line in output.splitlines()]
    if len(bodies) != len(CASES):
        raise ValueError(f"{source}: got {len(bodies)} translations, expected {len(CASES)}")
    for (name, _, _), actual, expected in zip(CASES, bodies, originals[target]):
        if actual != expected:
            raise ValueError(f"{source} -> {target} {name}: {actual.hex()} != {expected.hex()}")
    print(f"{source} -> {target}: {len(bodies)} exact array matches")
    return bodies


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
        source, fixture = out / f"arrays-{isa}.S", out / f"arrays-{isa}.so"
        source.write_text(assembly(isa))
        subprocess.run([args.zig, "cc", "-target", triple, "-nostdlib", "-shared", "-fPIC",
                        source, "-o", fixture], check=True)
        originals[isa] = extract(fixture.read_bytes(), machine, len(CASES))

    translated = {
        target: translate(args.translator.resolve(), source, target, originals)
        for source, target in (("x64", "arm64"), ("arm64", "x64"))
    }
    (out / "array_tables.h").write_text(tables())
    for target, bodies in translated.items():
        asm = out / f"test-arrays-{target}.S"
        asm.write_text(embed("native", originals[target]) + embed("ob", bodies))
        program = out / f"check-arrays-{target}"
        subprocess.run([args.zig, "cc", "-target", TARGETS[target][0], "-static", "-O2", "-s",
                        "-I", out, HERE / "arrays.c", asm, "-o", program], check=True)
        print(f"Built {program}")


if __name__ == "__main__":
    main()
