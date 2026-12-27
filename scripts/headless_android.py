"""Disposable Android x86_64 game test. The host AVD may have no window."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import time
import uuid
import zipfile
from contextlib import contextmanager

PACKAGE = "io.opencore.headless"
APK = Path(__file__).resolve().parents[1] / "headless-test/build/outputs/apk/debug/headless-test-debug.apk"


def tool(name):
    sdk = os.getenv("ANDROID_HOME") or os.getenv("ANDROID_SDK_ROOT")
    folder = "platform-tools" if name == "adb" else "emulator"
    if sdk:
        binary = Path(sdk) / folder / (name + (".exe" if os.name == "nt" else ""))
        if binary.is_file():
            return str(binary)
    return shutil.which(name) or name


def adb(serial, *args, timeout=25, check=True):
    proc = subprocess.run([tool("adb"), "-s", serial, *args], timeout=timeout,
                          capture_output=True)
    if check and proc.returncode:
        raise RuntimeError("adb " + args[0] + " failed (exit " + str(proc.returncode) + ")")
    return proc.stdout.decode("utf-8", "replace").strip()


@contextmanager
def device(serial, avd, port):
    if not avd:
        if not serial or not re.fullmatch(r"emulator-\d+", serial):
            raise ValueError("supply an x64 emulator --serial or --avd")
        yield serial
        return
    if not re.fullmatch(r"[\w.-]+", avd) or port % 2 or not 5554 <= port <= 5682:
        raise ValueError("invalid AVD name or port")
    serial = f"emulator-{port}"
    devices = subprocess.check_output([tool("adb"), "devices"], timeout=15).decode()
    if re.search(rf"^{serial}\s", devices, re.M):
        raise RuntimeError("AVD port already in use")
    with subprocess.Popen([tool("emulator"), "-avd", avd, "-port", str(port), "-no-window",
                           "-no-audio", "-no-snapshot", "-read-only", "-no-boot-anim"],
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as proc:
        try:
            deadline = time.monotonic() + 150
            while time.monotonic() < deadline and proc.poll() is None:
                if adb(serial, "shell", "getprop", "sys.boot_completed", check=False) == "1":
                    if adb(serial, "emu", "avd", "name").splitlines()[0].strip() != avd:
                        raise RuntimeError("unexpected AVD on port")
                    try:
                        yield serial
                    finally:
                        if proc.poll() is None:
                            adb(serial, "emu", "kill", check=False)
                    return
                time.sleep(1)
            raise RuntimeError("AVD did not boot")
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    proc.kill()


def pack_fixture(root, instance, output):
    """Pack only the test runtime and one instance. Never pull in saves or account files."""
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]{0,127}", instance) or ".." in instance:
        raise ValueError("invalid test instance ID")
    root = root.resolve(strict=True)
    base = root / "instances" / instance
    game = base / ".minecraft"
    paths = [root / "runtime", base / "instance.json", base / "launch-profile.json",
             game / "assets", game / "versions", game / "libraries"]
    for item in ["mods", "config", "options.txt"]:
        if (game / item).exists():
            paths.append(game / item)
    with tarfile.open(fileobj=output, mode="w", format=tarfile.GNU_FORMAT, dereference=True) as archive:
        for path in paths:
            if path.resolve(strict=True) != path:
                raise ValueError("fixture contains linked paths")
            for entry in ([path] if path.is_file() else [path, *path.rglob("*")]):
                if entry.is_symlink() or getattr(entry, "is_junction", lambda: False)():
                    raise ValueError("fixture contains links")
                if not entry.is_file() and not entry.is_dir():
                    raise ValueError("unexpected fixture file type")
                rel = entry.relative_to(root).as_posix()
                if rel == "runtime/verify-cache" or rel.startswith("runtime/verify-cache/"):
                    continue
                archive.add(entry, arcname="files/" + rel, recursive=False)
    if json.loads((base / "instance.json").read_text(encoding="utf-8"))["id"] != instance:
        raise ValueError("fixture instance ID mismatch")


def parse_events(log, run_id, goal, result):
    for line in log.splitlines():
        if not line.startswith(run_id + " "):
            continue
        event = line[33:]
        agent = re.fullmatch(r"AGENT (\d+) (\d+) DENIED REPLAY", event)
        if agent and int(agent[2]) == 5:
            result["agent"] = {"mod_jars": int(agent[1]), "audited_calls": int(agent[2]),
                               "stop_denied": True, "replay": True}
        if re.fullmatch(r"PHASE [A-Z_]+", event):
            phase = event.split()[1]
            if phase not in result["phases"]:
                result["phases"].append(phase)
        if re.fullmatch(r"FAIL [A-Z_]+", event):
            raise RuntimeError(event)
        match = re.fullmatch(r"PASS (ready|frames) (\d+) (\d+) (\d+) (\d+) (\d+)", event)
        if match:
            if result.get("agent_required") and "agent" not in result:
                raise RuntimeError("missing Agent assertions")
            reached, frames, millis, completed, failed, delta = match.groups()
            if (goal == "ready" and reached != goal) or not 3 <= int(delta) <= int(frames):
                raise RuntimeError("insufficient startup evidence")
            result.update(reached=reached, frames=int(frames), startup_ms=int(millis),
                          frames_after_milestone=int(delta),
                          callbacks=int(completed), callback_errors=int(failed))
            if int(failed):
                raise RuntimeError("mod callback failed")
            return True
    return False


def observe(serial, args, result):
    run_id = uuid.uuid4().hex
    result["phases"] = []
    result["agent_required"] = args.agent
    launch = adb(serial, "shell", "am", "start", "-W", "-n", PACKAGE + "/.ProbeActivity",
                 "--es", "run", run_id, "--es", "instance", args.instance,
                 "--es", "renderer", args.renderer, "--es", "goal", args.goal,
                 "--ez", "agent", str(args.agent).lower())
    if "Status: ok" not in launch:
        raise RuntimeError("test activity did not start")
    deadline = time.monotonic() + args.timeout
    while time.monotonic() < deadline:
        log = adb(serial, "logcat", "-d", "-v", "raw", "-s", "OCHeadless:I", timeout=10)
        if parse_events(log, run_id, args.goal, result):
            for _ in range(16):
                if not adb(serial, "shell", "pidof", PACKAGE, check=False):
                    result["exit"] = "process-ended"
                    return
                time.sleep(.25)
            result["exit"] = "force-stop"
            return
        if not adb(serial, "shell", "pidof", PACKAGE, check=False):
            # The process may have exited between the log read and the pid query.
            log = adb(serial, "logcat", "-d", "-v", "raw", "-s", "OCHeadless:I")
            if parse_events(log, run_id, args.goal, result):
                result["exit"] = "process-ended"
                return
            raise RuntimeError("test process disappeared before assertion")
        time.sleep(.6)
    raise TimeoutError("no " + args.goal + " signal within game deadline")


def run_android(args, result):
    if not args.fixture or not args.instance:
        raise ValueError("L3 requires --fixture and --instance")
    with zipfile.ZipFile(APK) as apk:
        if {p.split("/")[1] for p in apk.namelist() if p.startswith("lib/")} != {"x86_64"}:
            raise RuntimeError("expected x86_64-only test APK")
    with device(args.serial, args.avd, args.port) as serial:
        shell = lambda *a, **kw: adb(serial, "shell", *a, **kw)
        if shell("getprop", "ro.product.cpu.abi") != "x86_64" or shell("getprop", "ro.kernel.qemu") != "1":
            raise RuntimeError("refusing non-x64 or non-emulator target")
        if "package:" + PACKAGE in shell("pm", "list", "packages", "-u", PACKAGE):
            raise RuntimeError("test package already exists, refusing to replace it")
        result.update(serial=serial, goal=args.goal, renderer=args.renderer, instance=args.instance)
        with tempfile.TemporaryDirectory() as stage:
            seed = Path(stage) / "seed.tar"
            with seed.open("wb") as archive:
                pack_fixture(args.fixture, args.instance, archive)
            result["seed_bytes"] = seed.stat().st_size
            if "Success" not in adb(serial, "install", "-t", "--abi", "x86_64", str(APK), timeout=90):
                raise RuntimeError("test APK install failed")
            try:
                remote = "/data/local/tmp/oc-" + uuid.uuid4().hex
                shell("mkdir", "-m", "700", remote)
                try:
                    adb(serial, "push", str(seed), remote + "/seed.tar", timeout=240)
                    with seed.open("rb") as stream:
                        digest = hashlib.file_digest(stream, "sha256").hexdigest()
                    if shell("sha256sum", remote + "/seed.tar", timeout=90).split()[0] != digest:
                        raise RuntimeError("fixture transfer checksum mismatch")
                    shell(f"cat {remote}/seed.tar | run-as {PACKAGE} tar -xf -", timeout=180)
                    shell("run-as", PACKAGE, "mkdir", "-p", "files/instances/" + args.instance + "/natives")
                finally:
                    shell("rm", "-f", remote + "/seed.tar")
                    shell("rmdir", remote)
                observe(serial, args, result)
            finally:
                path = shell("pm", "path", PACKAGE).removeprefix("package:")
                if (not re.fullmatch(r"/data/app/[\w./=+~-]+/base.apk", path)
                        or shell("sha256sum", path).split()[0] != hashlib.sha256(APK.read_bytes()).hexdigest()):
                    raise RuntimeError("cannot verify test package ownership for cleanup")
                shell("am", "force-stop", PACKAGE)
                if "Success" not in adb(serial, "uninstall", PACKAGE, timeout=60):
                    raise RuntimeError("could not remove test package")
                result["cleaned"] = True
