import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import headless
import headless_android as android


class HeadlessTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.run_id = "a" * 32
        self.result = {"phases": []}

    def parse(self, event, goal="ready"):
        return android.parse_events(self.run_id + " " + event, self.run_id, goal, self.result)

    def test_old_run_and_splash_are_not_success(self):
        self.assertFalse(android.parse_events("b" * 32 + " PASS ready 60 10 0 0 5", self.run_id,
                                              "ready", self.result))
        self.assertFalse(self.parse("PHASE GRAPHICS"))
        self.assertFalse(self.parse("PHASE READY"))
        self.assertEqual(self.result["phases"], ["GRAPHICS", "READY"])
        with self.assertRaises(RuntimeError):
            self.parse("PASS frames 60 10 0 0 3")
        with self.assertRaises(RuntimeError):
            self.parse("PASS ready 60 10 0 0 2")
        self.assertTrue(self.parse("PASS ready 60 10 206 0 4"))
        self.assertEqual(self.result["callbacks"], 206)

    def test_agent_requires_current_probe_and_audit(self):
        self.result["agent_required"] = True
        for event in ["AGENT 152 0 DENIED REPLAY", "AGENT 152 5 DENIED"]:
            self.parse(event)
            with self.assertRaisesRegex(RuntimeError, "missing Agent"):
                self.parse("PASS ready 60 10 206 0 4")
        self.parse("AGENT 152 5 DENIED REPLAY")
        self.assertTrue(self.parse("PASS ready 60 10 206 0 4"))
        self.assertEqual(self.result["agent"]["mod_jars"], 152)
        self.assertTrue(self.result["agent"]["stop_denied"])

    def test_failure_and_weak_goal(self):
        with self.assertRaisesRegex(RuntimeError, "SHADERS"):
            self.parse("FAIL SHADERS")
        with self.assertRaisesRegex(RuntimeError, "callback"):
            self.parse("PASS ready 61 10 2 1 3")
        self.assertTrue(self.parse("PASS frames 61 10 2 0 3", "frames"))
        self.assertEqual(self.result["reached"], "frames")

    def test_fixture_scope(self):
        base = self.root / "instances/test"
        game = base / ".minecraft"
        for directory in [self.root / "runtime", game / "assets", game / "libraries", game / "versions",
                          game / "saves", game / "mods", self.root / "instances/other"]:
            directory.mkdir(parents=True)
            (directory / "example").write_bytes(b"example")
        (base / "instance.json").write_text('{"id":"test"}')
        (base / "launch-profile.json").write_text("{}")
        (self.root / "accounts.json").write_text("{}")
        archive = io.BytesIO()
        android.pack_fixture(self.root, "test", archive)
        archive.seek(0)
        with tarfile.open(fileobj=archive) as packed:
            names = packed.getnames()
        self.assertIn("files/instances/test/.minecraft/mods/example", names)
        self.assertFalse(any("other" in p or "accounts" in p or "saves" in p for p in names))
        with self.assertRaises(ValueError):
            android.pack_fixture(self.root, "../other", io.BytesIO())

    def test_mod_jar_is_data_only(self):
        jar = self.root / "test.jar"
        with zipfile.ZipFile(jar, "w") as out:
            out.writestr("fabric.mod.json", json.dumps({"id": "test", "entrypoints": {
                "main": ["test.Main::init"], "client": ["other.Mod"]}}))
            out.writestr("test/Main.class", bytes.fromhex("cafebabe"))
        counts = {}
        headless.inspect_mods(self.root, counts)
        self.assertEqual(counts["local_entry_classes"], 1)
        self.assertEqual(counts["unresolved_entries"], 1)
        jar.write_bytes(b"bad archive")
        with self.assertRaisesRegex(ValueError, "test.jar"):
            headless.inspect_mods(self.root, {})

    def test_default_never_boots_emulator(self):
        with patch("sys.argv", ["headless.py"]):
            self.assertEqual(headless.arguments().levels, {"1"})
        with self.assertRaises(ValueError):
            with android.device("physical-serial", None, 5672):
                self.fail("unexpected target")

    def test_absent_inputs_leave_nonzero_report(self):
        target = self.root / "test.json"
        with patch("sys.argv", ["headless.py", "--levels", "2,3", "--report", str(target)]):
            with patch.object(headless, "run_android") as android_run:
                self.assertEqual(headless.main(headless.arguments()), 1)
                android_run.assert_not_called()
        report = json.loads(target.read_text())
        self.assertEqual(report["status"], "failed")
        self.assertEqual([c["status"] for c in report["checks"]], ["missing", "missing"])
