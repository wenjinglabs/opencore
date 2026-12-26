#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Optionally run a static Linux check as /init in a diskless QEMU system guest."""

import argparse
import os
from pathlib import Path
import select
import subprocess
import tempfile
import time


def initramfs(program):
    """A newc archive containing the executable and the guest console."""
    archive = bytearray()

    def entry(ino, name, mode, data=b"", major=0, minor=0):
        fields = [ino, mode, 0, 0, 1, 0, len(data), 0, 0, major, minor, len(name) + 1, 0]
        header = "070701" + "".join(f"{value:08x}" for value in fields)
        archive.extend((header + name + "\0").encode("ascii"))
        archive.extend(b"\0" * (-len(archive) % 4))
        archive.extend(data)
        archive.extend(b"\0" * (-len(archive) % 4))

    entry(1, "dev", 0o040755)
    entry(2, "dev/console", 0o020600, major=5, minor=1)
    entry(3, "dev/null", 0o020666, major=1, minor=3)
    entry(4, "init", 0o100755, program)
    entry(5, "TRAILER!!!", 0)
    archive.extend(b"\0" * (-len(archive) % 512))
    return archive


def monitor(stream, timeout):
    # /init cannot exit normally. Stop at its final line before Linux panics.
    deadline = time.monotonic() + timeout
    pending = b""
    while True:
        remaining = deadline - time.monotonic()
        if remaining <= 0 or not select.select([stream], [], [], remaining)[0]:
            raise SystemExit("Timed out waiting for the Linux check")
        chunk = os.read(stream.fileno(), 8192)
        if not chunk:
            raise SystemExit("QEMU exited before the check passed")
        pending += chunk
        while b"\n" in pending:
            line, pending = pending.split(b"\n", 1)
            line = line.rstrip(b"\r")
            print(line.decode(errors="replace"), flush=True)
            if line == b"PASS":
                return
            if line.startswith(b"FAIL") or b"Kernel panic" in line:
                raise SystemExit("Guest check failed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path, help="check-x64 or check-arm64")
    parser.add_argument("--kernel", required=True, type=Path, help="matching Linux kernel image")
    parser.add_argument("--qemu", help="matching qemu-system executable")
    parser.add_argument("--bios-dir", type=Path, help="QEMU firmware directory")
    parser.add_argument("--hvf", action="store_true", help="Apple Silicon ARM64 guest acceleration")
    parser.add_argument("--timeout", type=float, default=90, help="seconds until failure")
    args = parser.parse_args()
    program = args.program.read_bytes()
    if len(program) < 64 or program[:6] != b"\x7fELF\x02\x01":
        parser.error("expected a little-endian ELF64 binary")
    machine = int.from_bytes(program[18:20], "little")
    if machine == 183:
        command = [args.qemu or "qemu-system-aarch64", "-M", "virt,gic-version=3,highmem=off"]
        console = "ttyAMA0"
    elif machine == 62 and not args.hvf:
        command = [args.qemu or "qemu-system-x86_64", "-M", "pc"]
        console = "ttyS0"
    else:
        parser.error("expected x86-64 or AArch64, with --hvf only for AArch64")
    if args.hvf:
        command.extend(["-accel", "hvf,kernel-irqchip=off", "-cpu", "host"])
    else:
        command.extend(["-accel", "tcg", "-cpu", "max"])
    if args.bios_dir:
        command.extend(["-L", args.bios_dir])

    with tempfile.NamedTemporaryFile(suffix=".cpio") as initrd:
        initrd.write(initramfs(program))
        initrd.flush()
        command.extend([
            "-kernel", args.kernel, "-initrd", initrd.name,
            "-append", f"console={console} rdinit=/init quiet loglevel=5 panic=-1",
            "-m", "1200", "-smp", "2", "-nographic", "-nodefaults", "-serial", "stdio",
            "-no-reboot", "-nic", "none", "-monitor", "none",
        ])
        with subprocess.Popen(command, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as proc:
            try:
                monitor(proc.stdout, args.timeout)
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=2)
                    except subprocess.TimeoutExpired:
                        proc.kill()


if __name__ == "__main__":
    main()
