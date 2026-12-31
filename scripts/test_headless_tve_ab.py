"""Verify pairing and fixture guards without downloading or running mod code."""
import itertools
from pathlib import Path
import tempfile
import unittest

import headless_tve_ab as bench


class TveBenchmarkTest(unittest.TestCase):
    def test_balanced_four_group_order(self):
        groups = [list(bench.design(["baseline", "candidate"], i)) for i in range(4)]
        expected = set(itertools.product(["baseline", "candidate"], [True, False]))
        self.assertTrue(all(set(group) == expected for group in groups))
        self.assertEqual(sum(group[0][1] for group in groups), 2)
        for first in (True, False):
            self.assertEqual(
                sum(next(name for name, flag in group if flag == first) == "baseline"
                    for group in groups), 2)
        self.assertEqual(len({tuple(g) for g in groups}), 4)

    def test_paired_statistics_keep_orders_and_heap_separate(self):
        runs = []
        for tracked in (False, True):
            for group in range(2):
                for name, first in bench.design(["baseline", "candidate"], group):
                    value = (10 if name == "baseline" else 8) + group + (0 if first else 20)
                    report = {
                        "prewarm": [{"elapsed_ms": value, "peak_heap_bytes": value * 10},
                                    {"elapsed_ms": value / 2, "peak_heap_bytes": value * 5}],
                        "readonly": {"elapsed_ms": value * 2, "peak_heap_bytes": value * 20},
                    }
                    runs.append({"variant": name, "group": group, "prewarm_first": first,
                                 "tracked": tracked, "report": report})
        summary, pairs = bench.summarize(runs, ["baseline", "candidate"])
        self.assertEqual(summary["timing_ms"]["first_operation"]["baseline"]["no_hint"]["median"], 10.5)
        self.assertEqual(summary["timing_ms"]["after_readonly"]["candidate"]["no_hint"]["median"], 28.5)
        self.assertEqual(summary["heap_bytes"]["first_operation"]["candidate"]["no_hint"]["median"], 85)
        self.assertEqual(pairs["first_operation"]["no_hint"],
                         {"groups": 2, "candidate_lower_in_groups": 2, "median_paired_delta_ms": -2.0})

    def test_invalid_inventory_and_link_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp) / "mods"
            directory.mkdir()
            with self.assertRaisesRegex(ValueError, "exactly the pinned"):
                bench.check_mods(directory, {"missing.jar": {}})
            link = Path(tmp) / "linked-mods"
            link.symlink_to(directory, target_is_directory=True)
            with self.assertRaisesRegex(ValueError, "real mods directory"):
                bench.check_mods(link, {})


if __name__ == "__main__":
    unittest.main()
