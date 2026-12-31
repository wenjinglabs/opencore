"""OpenCore L1 host tests, L2 offline JAR checks and opt-in L3 x64 game smoke."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import tomllib
import xml.etree.ElementTree as ET
import zipfile

from headless_android import run_android

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_REPORT = ROOT / "build/headless/report.json"
MODULES = {"opencore": "testDebugUnitTest", "opencore-agent": "testDebugUnitTest",
           "opencore-plugins": "testDebugUnitTest", "opencore-compose": "testDebugUnitTest",
           "opencore-controls": "testDebugUnitTest",
           "opencore-optimizer": "test", "openbridge": "testDebugUnitTest",
           "openbridge-api": "test", "openbridge-game": "test"}


def command(cmd, *, cwd=ROOT, timeout=600):
    proc = subprocess.run(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          encoding="utf-8", errors="replace", timeout=timeout)
    if proc.returncode:
        # Retain failing test/task identifiers, not game logs or local paths.
        lines = proc.stdout.splitlines()
        failed = [s.strip() for s in lines if re.search(
            r"^test .* FAILED$|^> Task .* FAILED$| > .* FAILED$|AssertionError:|^FAIL: |^ERROR: ", s)]
        print("\n".join(lines[-15:]), file=sys.stderr)
        raise RuntimeError(f"exit {proc.returncode}: " + ", ".join(failed[:12])[:500])
    return proc.stdout


def gradle(args, *tasks):
    gradlew = ROOT / ("gradlew.bat" if os.name == "nt" else "gradlew")
    flags = ["--console=plain", "-PopencoreDevX64Only=true"]
    if not args.online:
        flags.append("--offline")
    if os.environ.get("JAVA_HOME"):
        flags.append("-Dorg.gradle.java.home=" + os.environ["JAVA_HOME"])
    return command([str(gradlew), *flags, *tasks])


def rust(args, result):
    output = command(["cargo", "test", "--locked", "--workspace", *([] if args.online else ["--offline"])],
                     cwd=ROOT / "rust")
    counts = re.findall(r"test result: ok\. (\d+) passed; \d+ failed; (\d+) ignored", output)
    result.update(passed=sum(int(n) for n, _ in counts), ignored=sum(int(n) for _, n in counts))
    if not result["passed"]:
        raise RuntimeError("no Rust tests ran")


def jvm(args, result):
    gradle(args, *(f":{module}:{task}" for module, task in MODULES.items()), "--continue")
    counts = {}
    for module, task in MODULES.items():
        directory = ROOT / module / "build/test-results" / task
        suites = [ET.parse(p).getroot() for p in directory.glob("TEST-*.xml")]
        counts[module] = sum(int(s.get("tests")) - int(s.get("skipped", "0")) for s in suites)
        if not counts[module] or any(int(s.get(k, 0)) for s in suites for k in ("failures", "errors")):
            raise RuntimeError("missing or failing test suite: " + module)
    result.update(modules=counts, passed=sum(counts.values()))


def python_tests(result):
    output = command([sys.executable, "-B", "-m", "unittest", "discover", "-s", "scripts"])
    count = re.search(r"Ran (\d+) tests?", output)
    if not count or int(count[1]) == 0:
        raise RuntimeError("no test runner checks")
    result["passed"] = int(count[1])


def inspect_mods(folder, result):
    """Read top-level metadata only. Mod classes and installer processors are never executed."""
    jars = sorted(folder.glob("*.jar"))
    if not jars:
        raise ValueError("empty mods directory")
    formats = {}
    entries = local = 0
    for path in jars:
        try:
            with zipfile.ZipFile(path) as jar:
                name = next((n for n in ("fabric.mod.json", "quilt.mod.json", "META-INF/neoforge.mods.toml",
                                         "META-INF/mods.toml") if n in jar.NameToInfo), None)
                if name is None or jar.getinfo(name).file_size > 1 << 20:
                    raise ValueError("missing or oversized loader metadata")
                data = jar.read(name).decode("utf-8-sig")
                if name.endswith(".json"):
                    meta = json.loads(data)
                    if name == "quilt.mod.json":
                        meta = meta["quilt_loader"]
                    ids = [meta["id"]]
                    for key in ("main", "client", "init", "client_init"):
                        hooks = meta.get("entrypoints", {}).get(key, [])
                        for hook in hooks if isinstance(hooks, list) else [hooks]:
                            entries += 1
                            if isinstance(hook, dict):
                                if hook.get("adapter", "default") != "default":
                                    continue
                                hook = hook["value"]
                            clazz = hook.split("::")[0].replace(".", "/") + ".class"
                            # A nested library or another mod can supply a class.
                            if clazz in jar.NameToInfo:
                                with jar.open(clazz) as stream:
                                    if stream.read(4) != b"\xca\xfe\xba\xbe":
                                        raise ValueError("invalid entry class")
                                local += 1
                else:
                    ids = [item["modId"] for item in tomllib.loads(data)["mods"]]
                if not ids or not all(isinstance(v, str) and v.strip() for v in ids):
                    raise ValueError("invalid mod identifier")
                formats[name] = formats.get(name, 0) + 1
        except (OSError, ValueError, TypeError, AttributeError, KeyError, zipfile.BadZipFile) as error:
            raise ValueError(f"{path.name}: invalid mod metadata ({type(error).__name__})") from error
    result.update(jars=len(jars), metadata=formats, declared_entries=entries,
                  local_entry_classes=local, unresolved_entries=entries - local)


def core_modpack(args, result):
    """Invoke actual Core health; no Gradle, Java, emulator, or mod execution."""
    if not args.fixture or not args.instance:
        raise FileNotFoundError("provide --fixture and --instance for --core-modpack")
    command = ["cargo", "run", "--quiet", "--locked", *([] if args.online else ["--offline"]),
               *(["--release"] if args.core_release else []),
               "-p", "opencore-install", "--example", "headless_modpack", "--",
               "--fixture", str(args.fixture.absolute()), "--instance", args.instance,
               "--prewarm", str(args.core_prewarm)]
    if args.core_prewarm_first:
        command.append("--prewarm-first")
    if args.core_strict:
        command.append("--strict")
    if args.core_timing_only:
        command.append("--timing-only")
    proc = subprocess.run(command, cwd=ROOT / "rust", stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, encoding="utf-8", errors="replace", timeout=1800)
    # The example emits aggregate issue codes, stats and measurement values,
    # never fixture paths or issue details. Do not forward raw build output or
    # panic text, which can contain local paths or input-derived strings.
    try:
        if len(proc.stdout) > 65536:
            raise ValueError("oversized Core report")
        data = json.loads(proc.stdout)
        if data["schema"] != 1 or type(data["passed"]) is not bool or not isinstance(data["readonly"], dict):
            raise ValueError("wrong Core report schema")
        if not isinstance(data["prewarm"], list) or len(data["prewarm"]) != args.core_prewarm:
            raise ValueError("wrong Core prewarm sample count")
        if data.get("prewarm_first") is not args.core_prewarm_first:
            raise ValueError("wrong Core operation order")
        if any(data[key] is not False for key in ("game_started", "graphics_tested", "network_enabled", "account_accessed")):
            raise ValueError("unexpected Core report scope")
    except (ValueError, TypeError, KeyError):
        raise RuntimeError(f"Core modpack runner did not produce a valid report (exit {proc.returncode})") from None
    # Keep diagnostics and prewarm stats even when health itself fails.
    result.update(data)
    result["cargo_offline"] = not args.online
    result["cargo_profile"] = "release" if args.core_release else "dev"
    if proc.returncode or not data["passed"]:
        raise RuntimeError("Core preflight reported blocking issues" if proc.returncode == 1 and not data["passed"]
                           else f"Core modpack runner failed (exit {proc.returncode})")


def classpath(args, fabric):
    if not args.libs:
        raise FileNotFoundError("missing --libs with trusted loader dependencies")
    names = [f"asm{suffix}-9.8.jar" for suffix in ("", "-analysis", "-commons", "-tree", "-util")]
    if fabric:
        names += ["fabric-loader-0.16.14.jar", "sponge-mixin-0.15.5+mixin.0.8.7.jar"]
    cp = []
    for name in names:
        matches = list(args.libs.rglob(name))
        if len(matches) != 1:
            raise ValueError("expected one copy of " + name)
        cp.append(str(matches[0].resolve()))
    return cp


def check_hooks(args, result, family, path):
    fabric = family == "fabric"
    cp = classpath(args, fabric)
    module = "openbridge-game" if fabric else "opencore-optimizer"
    cp.append(str(ROOT / module / "build/libs" / (module + "-1.0.0.jar")))
    java_home = os.environ.get("JAVA_HOME")
    java = str(Path(java_home) / "bin/java") if java_home else "java"
    javac = str(Path(java_home) / "bin/javac") if java_home else "javac"
    with tempfile.TemporaryDirectory() as tmp:
        cp.append(tmp)
        source = "CheckGameHooks" if fabric else "CheckLoaderHooks"
        main = source if fabric else "io.opencore.optimizer." + source
        command([javac, "-proc:none", "-cp", os.pathsep.join(cp), "-d", tmp,
                 str(ROOT / "scripts" / (source + ".java"))], cwd=tmp, timeout=60)
        output = command([java, "-Xverify:all", "-Djava.awt.headless=true", "-cp", os.pathsep.join(cp),
                          main, *([] if fabric else [family]), str(path.resolve(strict=True))],
                         cwd=tmp, timeout=90)
        checks = [line for line in output.splitlines() if " verified " in line]
        if not checks:
            raise RuntimeError("no matched hooks")
        result.update(artifact=path.name, verified=checks)


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--levels", default="1", help="comma-separated levels, e.g. 1,2 or 1,2,3")
    parser.add_argument("--report", type=Path, default=DEFAULT_REPORT)
    parser.add_argument("--online", action="store_true", help="allow Gradle/Cargo dependency resolution")
    parser.add_argument("--libs", type=Path, help="directory containing trusted ASM/Fabric libraries")
    parser.add_argument("--client", type=Path, help="1.21.8 intermediary client JAR")
    parser.add_argument("--loader", action="append", default=[], metavar="FAMILY=JAR")
    parser.add_argument("--mods", type=Path, help="directory containing mod JARs")
    parser.add_argument("--fixture", type=Path, help="trusted test files/ with runtime/ and instances/")
    parser.add_argument("--instance", help="instance ID inside --fixture")
    parser.add_argument("--core-modpack", action="store_true", help="L2 actual local Core preflight (no Java or emulator)")
    parser.add_argument("--core-prewarm", type=int, default=0, metavar="N",
                        help="also measure N Core prewarms (0..20; writes advisory hints, disposable fixture only)")
    parser.add_argument("--core-strict", action="store_true", help="treat Core preflight warnings as failures")
    parser.add_argument("--core-prewarm-first", action="store_true", help="prewarm before read-only health (requires nonzero --core-prewarm)")
    parser.add_argument("--core-release", action="store_true", help="build Core with its release profile")
    parser.add_argument("--core-timing-only", action="store_true", help="disable allocation accounting for Core timings")
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--avd", help="boot a temporary read-only AVD with -no-window")
    target.add_argument("--serial", help="existing dedicated x64 Android SDK emulator")
    parser.add_argument("--port", type=int, default=5672)
    parser.add_argument("--goal", choices=["ready", "frames"], default="ready")
    parser.add_argument("--agent", action="store_true", help="also verify the live Agent session during L3")
    parser.add_argument("--renderer", choices=["gl4es", "mobileglues", "angle"], default="mobileglues")
    parser.add_argument("--timeout", type=int, default=180, help="game startup deadline in seconds")
    args = parser.parse_args()
    args.levels = set(args.levels.split(","))
    if args.agent and "3" not in args.levels:
        parser.error("--agent requires level 3")
    if args.core_modpack and "2" not in args.levels:
        parser.error("--core-modpack requires level 2")
    if (args.core_prewarm or args.core_strict or args.core_timing_only or args.core_prewarm_first or args.core_release) and not args.core_modpack:
        parser.error("Core prewarm, strict, timing, order and release options require --core-modpack")
    if args.core_prewarm_first and args.core_prewarm == 0:
        parser.error("--core-prewarm-first requires nonzero --core-prewarm")
    if not 0 <= args.core_prewarm <= 20:
        parser.error("--core-prewarm requires 0..20 samples")
    if not args.levels <= {"1", "2", "3"} or args.timeout < 1:
        parser.error("invalid levels or deadline")
    if args.fixture and args.instance:
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}", args.instance) or ".." in args.instance:
            parser.error("invalid instance ID")
        game = args.fixture / "instances" / args.instance / ".minecraft"
        args.libs = args.libs or game / "libraries"
        if not args.core_modpack and (game / "mods").is_dir():
            args.mods = args.mods or game / "mods"
    return args


def main(args):
    start = time.monotonic()
    report = {"schema": 1, "levels": sorted(args.levels), "checks": [], "status": "running"}

    def save():
        args.report.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=args.report.parent, delete=False) as out:
            json.dump(report, out, indent=2, ensure_ascii=False)
            out.write("\n")
        os.replace(out.name, args.report)

    def step(name, action):
        began = time.monotonic()
        result = {"name": name}
        try:
            action(result)
            result["status"] = "passed"
        except (FileNotFoundError, ValueError) as exc:
            result.update(status="missing" if isinstance(exc, FileNotFoundError) else "failed",
                          error=str(exc)[:600])
        except subprocess.TimeoutExpired:
            result.update(status="failed", error="command timed out")
        except Exception as exc:
            result.update(status="failed", error=str(exc)[:600] or type(exc).__name__)
        result["elapsed_ms"] = round((time.monotonic() - began) * 1000)
        report["checks"].append(result)
        save()
        print(name, result["status"], result["elapsed_ms"], "ms", result.get("error", ""), flush=True)
        return result["status"] == "passed"

    save()
    if "1" in args.levels:
        step("L1.rust", lambda d: rust(args, d))
        step("L1.jvm", lambda d: jvm(args, d))
        step("L1.python", python_tests)
    if "2" in args.levels:
        if args.core_modpack:
            step("L2.core-modpack", lambda d: core_modpack(args, d))
        if args.mods:
            step("L2.mods", lambda d: inspect_mods(args.mods, d))
        targets = [("fabric", args.client)] if args.client else []
        for spec in args.loader:
            family, sep, path = spec.partition("=")
            if family not in ("forge", "neoforge", "quilt") or not sep or not path:
                step("L2.loader", lambda d: missing("expected forge, neoforge or quilt followed by =JAR"))
            else:
                targets.append((family, Path(path)))
        if targets:
            if step("L2.build", lambda d: gradle(args, ":openbridge-game:jar", ":opencore-optimizer:jar")):
                for family, path in targets:
                    step("L2." + family, lambda d: check_hooks(args, d, family, path))
        elif not args.mods and not args.loader and not args.core_modpack:
            step("L2.inputs", lambda d: missing("provide --mods, --client, --loader or --core-modpack"))
    if "3" in args.levels:
        if not args.fixture or not args.instance or not (args.serial or args.avd):
            step("L3.inputs", lambda d: missing("provide --fixture, --instance and --avd or --serial"))
        elif step("L3.build", lambda d: gradle(args, "-PopencoreHeadless=true", ":headless-test:assembleDebug")):
            step("L3.game", lambda d: run_android(args, d))
    report["elapsed_ms"] = round((time.monotonic() - start) * 1000)
    report["status"] = "passed" if all(c["status"] == "passed" for c in report["checks"]) else "failed"
    save()
    print("Report:", args.report)
    return int(report["status"] != "passed")


def missing(message):
    raise FileNotFoundError(message)


if __name__ == "__main__":
    sys.exit(main(arguments()))
