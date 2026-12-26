import unittest

from measure_x64_frames import summarize


def window(*times):
    return "FRAME_WINDOW\r\n4166666\r\n" + "".join(f"1\t{t}\t2\r\n" for t in times)


class PresentedFramesTest(unittest.TestCase):
    def test_not_the_render_rate_or_the_display_rate(self):
        output = window(0, 1, 10_000_000, 2**63 - 1) + window(
            30_000_000, 10_000_000, 20_000_000, 20_000_000
        )
        row = summarize(output)
        self.assertEqual(row["refresh_hz"], [240])
        self.assertEqual(row["presented_fps"], 100)
        self.assertEqual(row["frames"], 2)
        self.assertEqual(row["p95_ms"], 10)

    def test_includes_stalls_with_overlapping_history(self):
        result = summarize(window(1, 2) + window(2, 3, 70_000_003))
        self.assertEqual(result["max_ms"], 70)
        self.assertEqual(result["over_25_ms"], 1)

    def test_tail_reports_slowest_mean_time_and_nearest_rank(self):
        # 99 intervals of 5 ms plus 20 and 60 ms. Round the tail up to two.
        times = [1 + 5_000_000 * i for i in range(100)]
        result = summarize(window(1) + window(*times, 515_000_001, 575_000_001))
        self.assertEqual(result["frames"], 101)
        self.assertEqual(result["p99_ms"], 20)
        self.assertEqual(result["one_percent_low_fps"], 25)
        self.assertEqual(result["over_25_ms"], 1)

    def test_single_interval_is_its_own_tail(self):
        result = summarize(window(1) + window(1, 4_000_001))
        self.assertEqual(result["one_percent_low_fps"], 250)
        self.assertEqual(result["p99_ms"], 4)

    def test_rejects_missing_windows_and_stale_history(self):
        for data in ("", window(0), window(1) + window(1), window(1, 2) + window(3, 4)):
            with self.assertRaises(ValueError):
                summarize(data)


if __name__ == "__main__":
    unittest.main()
