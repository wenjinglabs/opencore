import tempfile
import unittest
from pathlib import Path

from startup_profile import analyze, partition


class StartupProfileTest(unittest.TestCase):
    def test_clipped_and_nested_durations(self):
        spans = [(0, 11, "mod", "a"), (2, 8, "mixin", "b"), (5, 7, "classBytes", "c")]
        self.assertEqual(list(partition(spans, 1, 10)), [
            (1, 2, "mod", "a"), (2, 5, "mixin", "b"), (5, 7, "classBytes", "c"),
            (7, 8, "mixin", "b"), (8, 10, "mod", "a")])
        with self.assertRaises(ValueError):
            list(partition([(1, 6, "a", "a"), (4, 8, "b", "b")], 0, 10))

    def test_workers_and_pause_overlap_do_not_inflate_totals(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "trace.tsv"
            path.write_text(
                "oc-startup-v1\t0\t1\t11000000\treport\t0\n"
                "span\t1\t3000000\t5000000\tmixin\tB\n"
                "span\t1\t0\t1000000\tmodList\t-\n"
                "span\t1\t2000000\t6000000\tmod\ta\n"
                "span\t2\t1000000\t8000000\tmixin\tC\n"
                "sample\t1\t4000000\tRUNNABLE\tfoo\n"
                "sample\t1\t6000000\tRUNNABLE\tbar;bar\n"
                "sample\t2\t6500000\tRUNNABLE\tbaz\n", encoding="utf-8")
            gc = Path(d) / "gc.log"
            gc.write_text("[2000000ns][12000ns] GC(0) Pause Young (Normal) 2.000ms\n", encoding="utf-8")
            result = analyze(path, gc)
            self.assertEqual(result["exclusiveClientMs"], {"unprobed": 6, "mixin": 2, "mod": 2})
            self.assertEqual(result["samplesOutsideProbes"]["frameHits"], {"bar": 1})
            self.assertEqual(result["overlappingGc"]["totalMs"], 1)
            self.assertEqual(result["modEntrypoints"][0]["inclusiveMs"], 4)

    def test_timeout_never_implies_a_complete_game_window(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "trace.tsv"
            path.write_text("oc-startup-v1\t0\t1\t0\ttimeout\t1\n"
                            "sample\t1\t5000000\tBLOCKED\tbar\n", encoding="utf-8")
            result = analyze(path)
            self.assertEqual(result["window"]["from"], "agentStart")
            self.assertEqual(result["window"]["to"], "lastObserved")
            self.assertEqual(result["missed"], 1)


if __name__ == "__main__":
    unittest.main()
