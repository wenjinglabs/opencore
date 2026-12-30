#!/usr/bin/env python3
"""Generate and exercise a deterministic synthetic Fabric pack with real Core.

No Minecraft/loader/mod binaries are downloaded or executed. The fixture has
valid ZIP containers and realistic metadata/dependencies, not playable mods.
Fault injection is restricted to a newly created disposable fixture.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
from pathlib import Path
import statistics
import subprocess
import tempfile
import time
import zipfile

INSTANCE = "synthetic-fabric"
MODS = 192
CLIENT = ".minecraft/versions/1.20.1/1.20.1.jar"
INDEX = ".minecraft/assets/indexes/5.json"
RECEIPT = f"opencore/repair/{INSTANCE}.json"
STARTUP = f"opencore/startup/{INSTANCE}.json"


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def jar(entries):
    """Fixed timestamps/modes and ZIP_STORED permit exact-byte and same-size edits."""
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", compression=zipfile.ZIP_STORED) as archive:
        for name, content in entries:
            entry = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, content)
    return data.getvalue()


def payload(label, size):
    return hashlib.shake_256(label.encode()).digest(size)


def mod_id(i):
    return f"fixture_mod_{i:03}"


def alias(i):
    return f"fixture_alias_{i:03}"


def nested_id(i):
    return f"fixture_nested_{i:03}"


def mod_archive(i, count, version="1.2.3", missing_nested=False):
    depends = {
        "minecraft": "1.20.*", "java": ">=17", "fabricloader": [">=0.16", "0.15.x"],
        alias((i + 2) % count): "*",
    }
    for offset in (1, 7, 13, 29):
        depends[mod_id((i + offset) % count)] = [">=1.0 <2", "3.0"]
    meta = {
        "schemaVersion": 1, "id": mod_id(i), "version": version,
        "name": f"Synthetic Mod {i:03}", "environment": "client",
        "provides": [alias(i), f"fixture_legacy_{i:03}"],
        "depends": depends,
        "breaks": {f"fixture_old_{i:03}": "<1.0"},
        "conflicts": {f"fixture_absent_{i:03}": [">=2.0", "1.5"]},
    }
    entries = []
    if i % 4 == 0:
        nested_meta = {
            "schemaVersion": 1, "id": nested_id(i), "version": "1.0.0",
            "environment": "client", "provides": [f"fixture_nested_alias_{i:03}"],
            "depends": {"minecraft": "1.20.*", "java": ">=17", "fabricloader": ">=0.16"},
        }
        nested_jar = jar([("fabric.mod.json", encoded(nested_meta)),
                          ("fixture/nested.data", payload(f"nested-{i}", 1024))])
        entries.append(("lib/nested.jar", nested_jar))
        meta["jars"] = [{"file": "lib/nested.jar"}]
        depends[nested_id(i)] = "*"
        if missing_nested:
            meta["jars"].append({"file": "lib/missing.jar"})
    entries.insert(0, ("fabric.mod.json", encoded(meta)))
    # Vary container and resource sizes without introducing executable class bytes.
    entries.append(("assets/fixture/data.bin", payload(f"mod-{i}", 4096 * (1 + i % 16))))
    return jar(entries)


def tree_hashes(root):
    """Fingerprint all generated pack inputs, excluding only disposable hints."""
    result = {}
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root)
        if path.is_symlink() or getattr(path, "is_junction", lambda: False)():
            raise AssertionError(f"Unexpected link in synthetic fixture: {relative}")
        if relative.parts[:2] == ("opencore", "startup"):
            continue
        if path.is_file():
            with path.open("rb") as handle:
                sha = hashlib.file_digest(handle, "sha256").hexdigest()
            result[relative.as_posix()] = {"bytes": path.stat().st_size, "sha256": sha}
    return result


def tree_digest(hashes):
    return hashlib.sha256(encoded(hashes)).hexdigest()


def create_fixture(root, count=MODS):
    if not 32 <= count <= 1000:
        raise ValueError("synthetic count must be 32..1000")
    if root.is_symlink() or getattr(root, "is_junction", lambda: False)():
        raise ValueError("fixture output must not be a link")
    if root.exists() and (not root.is_dir() or any(root.iterdir())):
        raise ValueError("fixture output must be a new or empty directory")
    root.mkdir(parents=True, exist_ok=True)
    home = root / "instances" / INSTANCE
    mods = home / ".minecraft/mods"
    files = []

    def managed(path, data):
        write(home / path, data)
        files.append({"path": path, "size": len(data),
                      "sha1": hashlib.sha1(data).hexdigest(), "url": ""})

    write(home / "instance.json", encoded({
        "id": INSTANCE, "name": "Synthetic offline fixture",
        "mcVersion": "1.20.1", "loader": "fabric", "loaderVersion": "0.16.14",
    }))
    # Real valid ZIP shape, synthetic resource only. These are not Java/game binaries.
    classpath = [CLIENT]
    managed(CLIENT, jar([("fixture/client.data", payload("client", 1 << 20))]))
    for i in range(4):
        rel = f".minecraft/libraries/fixture/lib{i}/1/lib{i}-1.jar"
        classpath.append(rel)
        managed(rel, jar([("fixture/library.data", payload(f"lib-{i}", (i + 1) << 15))]))
    profile = encoded({
        "mainClass": "fixture.NeverExecuted", "jvmArgs": [], "gameArgs": [],
        "assetsIndexName": "5", "classpath": classpath, "javaMajor": 17,
    })
    write(home / "launch-profile.json", profile)
    # Actual receipt data and asset SHA-1 paths; no real asset data.
    assets = {}
    first_asset = None
    for i in range(96):
        data = payload(f"asset-{i}", 128 * (1 + i % 16))
        digest = hashlib.sha1(data).hexdigest()
        path = f".minecraft/assets/objects/{digest[:2]}/{digest}"
        managed(path, data)
        assets[f"fixture/asset_{i:03}"] = {"hash": digest, "size": len(data)}
        if first_asset is None:
            first_asset = path
    managed(INDEX, encoded({"objects": assets}))
    write(root / RECEIPT, encoded({
        "profile": hashlib.sha1(profile).hexdigest(), "files": files,
    }))
    # Only the Core filesystem-presence checks will see these placeholders.
    write(root / "runtime/extracted/jre-17/bin/java", b"synthetic fixture; never executed")
    write(root / "runtime/extracted/jre-17/lib/server/libjvm.so", b"synthetic fixture; never loaded")
    for i in range(count):
        write(mods / f"mod_{i:03}.jar", mod_archive(i, count))
    write(mods / ".hidden.jar", b"hidden file ignored by Core")
    write(mods / "disabled.jar.disabled", b"disabled file ignored by Core")
    return {
        "instance": INSTANCE, "top_level_mod_jars": count,
        "nested_mod_jars": (count + 3) // 4, "managed_files": len(files),
        "classpath_jars": len(classpath), "asset_objects": len(assets),
        "first_asset": first_asset,
    }


def assert_stats(report, *, opened=None, reused=None, graph=None, published=None):
    prewarm = report["prewarm"]
    if not prewarm:
        raise AssertionError("missing prewarm samples")
    for index, sample in enumerate(prewarm):
        for key, expected in (("mods_opened", opened), ("mods_reused", reused),
                              ("graph_reused", graph), ("published", published)):
            if expected is not None:
                want = expected[index] if isinstance(expected, list) else expected
                if sample[key] != want:
                    raise AssertionError(f"prewarm[{index}].{key}: expected {want}, got {sample[key]}")


def invoke(binary, root, phase, hashes, *, samples=0, strict=True, warnings=None, errors=None, timing_only=False):
    warnings, errors = warnings or {}, errors or {}
    command = [str(binary.resolve()), "--fixture", str(root), "--instance", INSTANCE]
    if samples:
        command += ["--prewarm", str(samples)]
    if strict:
        command.append("--strict")
    if timing_only:
        command.append("--timing-only")
    before = tree_hashes(root)
    assert before == hashes, f"{phase}: inputs differ from expected before invocation"
    started = time.monotonic()
    child = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                           text=True, timeout=120)
    wall = (time.monotonic() - started) * 1000
    try:
        data = json.loads(child.stdout)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"{phase}: invalid Core report, exit={child.returncode}") from exc
    expected_pass = not errors and (not strict or not warnings)
    assert child.returncode == (0 if expected_pass else 1), (phase, child.returncode, data)
    assert data["schema"] == 1 and data["passed"] == expected_pass, (phase, data)
    assert all(marker not in child.stdout for marker in
               (str(root), "fixture_mod_", "fixture/nested.data", "fixture/asset_")), "report leaked input details"
    assert all(data[key] is False for key in
               ("game_started", "graphics_tested", "network_enabled", "account_accessed"))
    assert data["prewarm_may_write_hints"] == bool(samples)
    assert data["strict"] == strict and data["timings_include_allocator_tracking"] == (not timing_only)
    for measured in [data["readonly"], *data["prewarm"]]:
        if timing_only:
            assert measured["peak_heap_bytes"] is None
        else:
            assert type(measured["peak_heap_bytes"]) is int and measured["peak_heap_bytes"] >= 0
    actual = {level: {code: n for code, n in group.items() if n}
              for level, group in data["readonly"]["issue_counts"].items() if group}
    expected = {}
    if warnings:
        expected["WARNING"] = warnings
    if errors:
        expected["ERROR"] = errors
    assert actual == expected, (phase, actual, expected)
    assert len(data["prewarm"]) == samples, (phase, data)
    assert tree_hashes(root) == before, f"{phase}: Core modified fixture inputs"
    # The native report is intentionally aggregated: no fixture paths/raw details.
    prewarm = data["prewarm"]
    timings = [sample["elapsed_ms"] for sample in prewarm]
    return {
        "phase": phase, "strict": strict, "timing_only": timing_only, "exit_code": child.returncode,
        "input_tree_sha256": tree_digest(before), "inputs_unchanged": True,
        "process_elapsed_ms": round(wall, 3), "core": data,
        "prewarm_median_ms": statistics.median(timings) if timings else None,
    }


def link_guards(binary, root, clean_hash):
    """Only on the owned disposable fixture: prove linked hints/root refused."""
    result = []
    with tempfile.TemporaryDirectory(prefix="oc-pack-link-sentinel-", dir=root.parent) as tmp:
        external = Path(tmp)
        sentinel = external / "sentinel"
        sentinel.write_bytes(b"unchanged external sentinel")
        before = tree_hashes(external)

        def call(name, path=root, prewarm=True, expect=2):
            command = [str(binary.resolve()), "--fixture", str(path), "--instance", INSTANCE]
            if prewarm:
                command += ["--prewarm", "1"]
            child = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                   text=True, timeout=30)
            assert child.returncode == expect, (name, child.returncode, child.stdout)
            if expect == 2:
                assert not child.stdout
                assert str(root) not in child.stderr
            else:
                data = json.loads(child.stdout)
                assert data["passed"] and data["prewarm"] == []
            result.append({"case": name, "exit_code": child.returncode})

        # Confirm symlink capability once (Windows may not permit it).
        probe = external / "probe"
        try:
            probe.symlink_to(sentinel)
        except (OSError, NotImplementedError):
            return [{"case": "symlink_guards", "status": "skipped", "reason": "symlink unavailable"}]
        probe.unlink()

        for rel, allow_readonly in [
            ("opencore/startup", True),
            ("runtime/verify-cache", True),
            ("runtime/blobs", True),
            ("runtime/extracted", False),
        ]:
            path = root / rel
            backup = external / "backup"
            if path.exists():
                path.rename(backup)
            target = external / "linked-directory"
            target.mkdir()
            (target / "sentinel").write_bytes(b"verify no linked cache writes")
            target_before = tree_hashes(target)
            try:
                path.symlink_to(target, target_is_directory=True)
                call(f"linked_{rel.replace('/', '_')}")
                if allow_readonly:
                    call(f"readonly_ignores_linked_{rel.replace('/', '_')}", prewarm=False, expect=0)
                assert tree_hashes(target) == target_before
            finally:
                path.unlink()
                if backup.exists():
                    backup.rename(path)
                (target / "sentinel").unlink()
                target.rmdir()

        path = root / STARTUP
        backup = external / "hint-backup"
        path.rename(backup)
        try:
            path.symlink_to(sentinel)
            call("linked_selected_startup_hint")
            call("readonly_ignores_linked_selected_hint", prewarm=False, expect=0)
        finally:
            path.unlink()
            backup.rename(path)
        root_link = external / "linked-root"
        root_link.symlink_to(root, target_is_directory=True)
        try:
            call("linked_fixture_root", path=root_link, prewarm=False)
        finally:
            root_link.unlink()
        assert tree_hashes(external) == before
    assert tree_hashes(root) == clean_hash
    return result


def exercise(binary, root, count=MODS, warm_samples=5):
    if not 2 <= warm_samples <= 20:
        raise ValueError("warm samples must be 2..20")
    info = create_fixture(root, count)
    clean_hash = tree_hashes(root)
    home = root / "instances" / INSTANCE
    mods = home / ".minecraft/mods"
    cache = root / STARTUP
    phases = []

    def run(name, **kwargs):
        row = invoke(binary, root, name, tree_hashes(root), **kwargs)
        phases.append(row)
        print(name, "OK", row["exit_code"], row["core"]["readonly"]["issue_counts"], flush=True)
        return row["core"]

    # Default run must not write startup cache or any fixture input.
    run("readonly_clean")
    assert not cache.exists()
    c = run("cold_then_warm", samples=warm_samples)
    assert_stats(c, opened=[count] + [0] * (warm_samples - 1),
                 reused=[0] + [count] * (warm_samples - 1),
                 graph=[False] + [True] * (warm_samples - 1),
                 published=[True] + [False] * (warm_samples - 1))
    assert c["prewarm"][0]["jars_checked"] == info["classpath_jars"]
    assert all(s["jars_reused"] == info["classpath_jars"] for s in c["prewarm"][1:])
    cache_digest = hashlib.sha256(cache.read_bytes()).hexdigest()
    c = run("warm_new_process", samples=warm_samples)
    assert_stats(c, opened=0, reused=count, graph=True, published=False)
    assert hashlib.sha256(cache.read_bytes()).hexdigest() == cache_digest
    # Three independent process groups with bookkeeping disabled. Delete only
    # the generated hint in this owned scratch fixture; preserve all inputs.
    for repeat in range(3):
        cache.unlink()
        c = run(f"timing_only_cold_warm_{repeat + 1}", samples=warm_samples, timing_only=True)
        assert_stats(c, opened=[count] + [0] * (warm_samples - 1),
                     reused=[0] + [count] * (warm_samples - 1),
                     graph=[False] + [True] * (warm_samples - 1),
                     published=[True] + [False] * (warm_samples - 1))
        assert hashlib.sha256(cache.read_bytes()).hexdigest() == cache_digest

    provider = mods / "mod_001.jar"
    original = provider.read_bytes()
    changed = mod_archive(1, count, version="2.2.3")
    assert len(changed) == len(original)
    stamp = provider.stat()
    provider.write_bytes(changed)
    # Restore old mtime; on Unix the changed ctime/content identity must invalidate.
    import os
    os.utime(provider, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
    c = run("same_length_provider_edit", samples=2, warnings={"MOD_VERSION_MISMATCH": 4})
    assert_stats(c, opened=[1, 0], reused=[count - 1, count], graph=False)
    # Advisory warnings may pass normal mode, but strict mode failed above.
    run("same_edit_non_strict", strict=False, warnings={"MOD_VERSION_MISMATCH": 4})
    provider.write_bytes(original)
    c = run("restore_provider", samples=2)
    assert_stats(c, opened=[1, 0], reused=[count - 1, count], graph=[False, True])
    provider.unlink()
    c = run("remove_provider", samples=2, warnings={"MOD_DEPENDENCY_MISSING": 5})
    assert_stats(c, opened=0, reused=count - 1, graph=False)
    provider.write_bytes(original)
    c = run("restore_missing_provider", samples=2)
    assert_stats(c, opened=[1, 0], reused=[count - 1, count], graph=[False, True])

    dup = mods / "duplicate.jar"
    dup.write_bytes(mod_archive(11, count))
    c = run("duplicate_mod_id", samples=2, warnings={"DUPLICATE_MOD": 1})
    assert_stats(c, graph=False)
    dup.unlink()
    run("remove_duplicate", samples=2)

    nested = mods / "mod_000.jar"
    saved = nested.read_bytes()
    nested.write_bytes(mod_archive(0, count, missing_nested=True))
    c = run("missing_nested_jar", samples=2, warnings={"MOD_SCAN_PARTIAL": 1})
    assert_stats(c, opened=1, reused=count - 1, graph=False)
    nested.write_bytes(saved)
    run("restore_nested_jar", samples=2)

    broken = mods / "broken.jar"
    broken.write_bytes(b"not a zip")
    c = run("corrupt_zip", samples=2, warnings={"MOD_ARCHIVE_INVALID": 1, "MOD_SCAN_PARTIAL": 1})
    assert_stats(c, opened=1, reused=count, graph=False)
    broken.unlink()
    malformed = mods / "malformed.jar"
    malformed.write_bytes(jar([("fabric.mod.json", b"{broken")]))
    c = run("malformed_metadata", samples=2, warnings={"MOD_METADATA_INVALID": 1, "MOD_SCAN_PARTIAL": 1})
    assert_stats(c, opened=1, reused=count, graph=False)
    malformed.unlink()
    forge = mods / "wrong_loader.jar"
    forge.write_bytes(jar([("META-INF/mods.toml", b'modLoader="javafml"\n[[mods]]\nmodId="fixture_forge"\nversion="1"')]))
    c = run("loader_mismatch", samples=2, warnings={"LOADER_MISMATCH": 1})
    assert_stats(c, opened=1, reused=count, graph=False)
    forge.unlink()
    run("restore_clean_graph", samples=2)

    asset = home / info["first_asset"]
    saved = asset.read_bytes()
    asset.write_bytes(bytes([saved[0] ^ 1]) + saved[1:])
    c = run("receipt_asset_sha_corrupt", samples=2, warnings={"FILE_CORRUPT": 1})
    # Warming does not authorize a receipt skip on a real launch. The graph
    # remains reusable while read-only receipt integrity reports the fault.
    assert_stats(c, opened=0, reused=count, graph=True)
    asset.write_bytes(saved)
    # A blocking error must fail even without --strict, and no repair may
    # materialize the missing managed file.
    client = home / CLIENT
    saved_client = client.read_bytes()
    client.unlink()
    run("managed_client_missing", strict=False, errors={"FILE_MISSING": 1})
    assert not client.exists()
    client.write_bytes(saved_client)
    # Without a receipt, the real fallback structural index check must fail.
    receipt = root / RECEIPT
    saved_receipt, saved_index = receipt.read_bytes(), (home / INDEX).read_bytes()
    receipt.unlink()
    (home / INDEX).write_bytes(b'{"objects":null}')
    run("unreceipted_invalid_asset_index", strict=False, errors={"ASSET_INDEX_INVALID": 1})
    (home / INDEX).write_bytes(saved_index)
    receipt.write_bytes(saved_receipt)
    # Refill the jar hint invalidated by the exact-byte client restoration.
    run("restore_managed_inputs", samples=2)
    c = run("restored_final", samples=warm_samples)
    assert_stats(c, opened=0, reused=count, graph=True, published=False)
    assert tree_hashes(root) == clean_hash, "test fault restoration changed original inputs"
    invalid_arguments = []
    for name, args in [
        ("missing_fixture", ["--instance", INSTANCE]),
        ("invalid_instance_path", ["--fixture", str(root), "--instance", "../Escape"]),
        ("too_many_samples", ["--fixture", str(root), "--instance", INSTANCE, "--prewarm", "21"]),
        ("duplicate_instance", ["--fixture", str(root), "--instance", INSTANCE, "--instance", INSTANCE]),
    ]:
        child = subprocess.run([str(binary.resolve()), *args], stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, text=True, timeout=30)
        assert child.returncode == 2 and not child.stdout, (name, child.returncode)
        assert str(root) not in child.stderr
        invalid_arguments.append({"case": name, "exit_code": child.returncode, "input_unchanged": tree_hashes(root) == clean_hash})
        assert invalid_arguments[-1]["input_unchanged"]
    guards = link_guards(binary, root, clean_hash)
    timing = [row["core"] for row in phases if row["phase"].startswith("timing_only_cold_warm_")]
    tracked = next(row["core"] for row in phases if row["phase"] == "cold_then_warm")
    cold = [row["prewarm"][0]["elapsed_ms"] for row in timing]
    warm = [sample["elapsed_ms"] for row in timing for sample in row["prewarm"][1:]]
    return {
        "schema": 1,
        "scope": "Actual Rust Core read-only health and opt-in startup prewarm, deterministic synthetic offline Fabric metadata pack; no game/JVM/Android/mod code execution, no network, no repair. Not a playable pack or device performance measurement. Core elapsed/heap are host profile measurements; process elapsed includes invocation. Cold means startup hints absent, not OS page-cache or cold disk. Timing-only groups disable allocator bookkeeping; tracked measurements are separately identified.",
        "timing_only_summary": {
            "independent_processes": len(timing), "cold_samples": cold, "warm_samples": warm,
            "readonly_median_ms": statistics.median(row["readonly"]["elapsed_ms"] for row in timing),
            "cold_prewarm_median_ms": statistics.median(cold),
            "warm_prewarm_median_ms": statistics.median(warm),
            "warm_prewarm_p90_ms": sorted(warm)[(len(warm) * 9 + 9) // 10 - 1],
        },
        "tracked_heap_summary": {
            "readonly_peak_bytes": tracked["readonly"]["peak_heap_bytes"],
            "cold_prewarm_peak_bytes": tracked["prewarm"][0]["peak_heap_bytes"],
            "warm_prewarm_median_peak_bytes": statistics.median(s["peak_heap_bytes"] for s in tracked["prewarm"][1:]),
        },
        "fixture": info, "clean_inputs": len(clean_hash), "clean_input_bytes": sum(x["bytes"] for x in clean_hash.values()),
        "clean_input_tree_sha256": tree_digest(clean_hash), "clean_inputs_restored": True,
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "phases": phases, "invalid_argument_checks": invalid_arguments, "link_guard_checks": guards,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("--generate", type=Path, help="create a new/empty synthetic installed fixture")
    target.add_argument("--exercise", type=Path, metavar="CORE_BINARY", help="exercise a disposable synthetic fixture with this Core binary")
    parser.add_argument("--mods", type=int, default=MODS)
    parser.add_argument("--warm-samples", type=int, default=5)
    parser.add_argument("--report", type=Path, help="output JSON (required for --exercise)")
    args = parser.parse_args()
    if args.generate:
        info = create_fixture(args.generate, args.mods)
        hashes = tree_hashes(args.generate)
        info.update(input_files=len(hashes), input_bytes=sum(v["bytes"] for v in hashes.values()),
                    input_tree_sha256=tree_digest(hashes))
        print(json.dumps(info, indent=2, ensure_ascii=False))
        return
    if not args.report:
        parser.error("--exercise requires --report")
    args.report.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="oc-headless-pack-", dir=args.report.parent) as tmp:
        report = exercise(args.exercise, Path(tmp), args.mods, args.warm_samples)
    args.report.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print(f"Passed {len(report['phases'])} Core phases; original inputs restored.")


if __name__ == "__main__":
    main()
