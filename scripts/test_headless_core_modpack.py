"""Regression for the L2 Core-only host dispatch and aggregate report boundary."""
import json
from pathlib import Path
from types import SimpleNamespace
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import headless


def core_report(passed=True, samples=0):
    return {
        "schema": 1, "scope": "read-only Core health and optional advisory prewarm; no game or mod execution",
        "game_started": False, "graphics_tested": False, "network_enabled": False,
        "account_accessed": False, "prewarm_may_write_hints": bool(samples), "prewarm_first": False,
        "timings_include_allocator_tracking": True, "strict": True, "passed": passed,
        "readonly": {"elapsed_ms": 3.0, "peak_heap_bytes": 100,
                     "issue_counts": {} if passed else {"WARNING": {"MOD_DEPENDENCY_MISSING": 1}}},
        "prewarm": [{"elapsed_ms": 2.0, "peak_heap_bytes": 80, "mods_opened": 1,
                     "mods_reused": 0, "graph_reused": False, "published": True}] * samples,
    }


class CoreModpackDispatchTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "instances/demo/.minecraft/mods").mkdir(parents=True)
        self.report = self.root / "report.json"

    def args(self, *extra):
        with patch("sys.argv", ["headless.py", "--levels", "2", "--core-modpack",
                                "--fixture", str(self.root), "--instance", "demo",
                                "--report", str(self.report), *extra]):
            return headless.arguments()

    def test_core_only_dispatch_no_python_duplicate_or_android(self):
        args = self.args()
        self.assertIsNone(args.mods)
        self.assertEqual(args.core_prewarm, 0)
        with patch.object(headless, "core_modpack", side_effect=lambda a, r: r.update(core_report())) as core, \
                patch.object(headless, "inspect_mods") as previous, \
                patch.object(headless, "gradle") as gradle, \
                patch.object(headless, "run_android") as android:
            self.assertEqual(headless.main(args), 0)
            core.assert_called_once()
            previous.assert_not_called()
            gradle.assert_not_called()
            android.assert_not_called()
        result = json.loads(self.report.read_text())
        self.assertEqual(result["status"], "passed")
        self.assertEqual([s["name"] for s in result["checks"]], ["L2.core-modpack"])

    def test_explicit_python_mod_check_can_still_be_requested(self):
        explicit = self.root / "instances/demo/.minecraft/mods"
        args = self.args("--mods", str(explicit))
        self.assertEqual(args.mods, explicit)

    def test_invokes_locked_offline_core_and_retains_scope(self):
        args = self.args("--core-prewarm", "2", "--core-strict")
        with patch.object(headless.subprocess, "run",
                          return_value=subprocess.CompletedProcess([], 0, json.dumps(core_report(samples=2)), "")) as run:
            result = {}
            headless.core_modpack(args, result)
        command = run.call_args.args[0]
        self.assertEqual(command[:5], ["cargo", "run", "--quiet", "--locked", "--offline"])
        self.assertIn("headless_modpack", command)
        self.assertEqual(command[-3:], ["--prewarm", "2", "--strict"])
        self.assertFalse(result["game_started"])
        self.assertTrue(result["prewarm_may_write_hints"])
        self.assertTrue(result["cargo_offline"])

    def test_timing_only_flag_propagates(self):
        args = self.args("--core-timing-only")
        data = core_report()
        data["timings_include_allocator_tracking"] = False
        data["readonly"]["peak_heap_bytes"] = None
        with patch.object(headless.subprocess, "run",
                          return_value=subprocess.CompletedProcess([], 0, json.dumps(data), "")) as run:
            result = {}
            headless.core_modpack(args, result)
        self.assertEqual(run.call_args.args[0][-1], "--timing-only")
        self.assertIsNone(result["readonly"]["peak_heap_bytes"])
        self.assertFalse(result["timings_include_allocator_tracking"])

    def test_first_operation_release_flags_and_order_validation(self):
        args = self.args("--core-prewarm", "2", "--core-prewarm-first", "--core-release")
        data = core_report(samples=2)
        data["prewarm_first"] = True
        with patch.object(headless.subprocess, "run",
                          return_value=subprocess.CompletedProcess([], 0, json.dumps(data), "")) as run:
            result = {}
            headless.core_modpack(args, result)
        command = run.call_args.args[0]
        self.assertIn("--release", command[:command.index("--")])
        self.assertEqual(command[-1], "--prewarm-first")
        self.assertEqual(result["cargo_profile"], "release")
        self.assertTrue(result["prewarm_first"])
        data["prewarm_first"] = False
        with patch.object(headless.subprocess, "run",
                          return_value=subprocess.CompletedProcess([], 0, json.dumps(data), "")):
            with self.assertRaisesRegex(RuntimeError, "valid report"):
                headless.core_modpack(args, {})

    def test_strict_failure_keeps_actual_core_diagnostics(self):
        args = self.args("--core-strict")
        with patch.object(headless.subprocess, "run",
                          return_value=subprocess.CompletedProcess([], 1, json.dumps(core_report(False)), "sensitive/a/b")):
            result = {}
            with self.assertRaisesRegex(RuntimeError, "blocking issues"):
                headless.core_modpack(args, result)
        self.assertEqual(result["readonly"]["issue_counts"], {"WARNING": {"MOD_DEPENDENCY_MISSING": 1}})
        self.assertNotIn("sensitive/a/b", json.dumps(result))

    def test_refuses_bad_scope_or_schema_without_forwarding_stderr(self):
        args = self.args()
        bad = core_report()
        bad["game_started"] = True
        for output in (json.dumps(bad), "not JSON", json.dumps({"schema": 99})):
            with patch.object(headless.subprocess, "run",
                              return_value=subprocess.CompletedProcess([], 0, output, "private/path")):
                with self.assertRaisesRegex(RuntimeError, "valid report") as err:
                    headless.core_modpack(args, {})
                self.assertNotIn("private/path", str(err.exception))

    def test_core_argument_bounds(self):
        cases = [
            ["--core-modpack", "--levels", "1"],
            ["--core-prewarm", "1", "--levels", "2"],
            ["--core-timing-only", "--levels", "2"],
            ["--core-release", "--levels", "2"],
            ["--core-prewarm-first", "--levels", "2"],
            ["--core-modpack", "--levels", "2", "--core-prewarm-first"],
            ["--core-modpack", "--levels", "2", "--core-prewarm", "21"],
            ["--core-modpack", "--levels", "2", "--core-prewarm", "-1"],
            ["--core-modpack", "--levels", "2", "--fixture", str(self.root), "--instance", "../bad"],
        ]
        for argv in cases:
            with patch("sys.argv", ["headless.py", *argv]), patch("sys.stderr"):
                with self.assertRaises(SystemExit):
                    headless.arguments()


if __name__ == "__main__":
    unittest.main()
