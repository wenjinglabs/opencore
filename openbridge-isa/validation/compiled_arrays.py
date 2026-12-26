#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Translate scalar C array loops and build Linux differential tests for both ISAs."""

import argparse
import os
from pathlib import Path
import subprocess

import build


HERE = Path(__file__).resolve().parent
SOURCE = HERE / "array_cases.c"
COUNT = 6


def compile_cases(zig, out, isa, opt):
    triple, machine = build.TARGETS[isa]
    fixture = out / f"compiled-arrays-{isa}-{opt}.so"
    subprocess.run([
        zig, "cc", "-target", triple, f"-{opt}", "-ffreestanding", "-fno-stack-protector",
        "-fomit-frame-pointer", "-fno-vectorize", "-fno-slp-vectorize", "-fno-unroll-loops",
        "-g0", "-nostdlib", "-shared", "-fPIC", SOURCE, "-o", fixture,
    ], check=True)
    return build.extract(fixture.read_bytes(), machine, COUNT)


def translate(translator, isa, bodies):
    request = "".join(body.hex() + "\n" for body in bodies)
    output = subprocess.check_output([translator, f"{isa}-array"], input=request, text=True)
    translated = [bytes.fromhex(line) for line in output.splitlines()]
    if len(translated) != len(bodies) or not all(translated):
        raise ValueError(f"{isa}: expected {len(bodies)} nonempty translations")
    return translated


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--translator", required=True, type=Path, help="openbridge-isa binary")
    parser.add_argument("--zig", default=os.environ.get("ZIG", "zig"), help="Zig executable")
    parser.add_argument("--out", type=Path, default=HERE / "build", help="build directory")
    args = parser.parse_args()
    translator = args.translator.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)

    for source, target in (("x64", "arm64"), ("arm64", "x64")):
        assembly = out / f"compiled-arrays-{target}.S"
        parts = []
        for opt in ("O2", "Os"):
            original = compile_cases(args.zig, out, source, opt)
            translated = translate(translator, source, original)
            # First normalize both the loop layout and scratch registers.
            # A further full round trip should preserve that canonical form.
            back = translate(translator, target, translated)
            again = translate(translator, source, back)
            stable = translate(translator, target, again)
            for i, (second, fourth) in enumerate(zip(back, stable)):
                if second != fourth:
                    raise ValueError(f"{source} -> {target} -{opt} leaf_{i}: unstable round trip")
            parts.append(build.embed(opt, translated))
            print(f"{source} -> {target} -{opt}: {COUNT} stable array translations")
        assembly.write_text("".join(parts))
        program = out / f"check-compiled-{target}"
        subprocess.run([
            args.zig, "cc", "-target", build.TARGETS[target][0], "-static", "-O2", "-s",
            "-DCHECK_ARRAYS", SOURCE, assembly, "-o", program,
        ], check=True)
        print(f"Built {program}")


if __name__ == "__main__":
    main()
