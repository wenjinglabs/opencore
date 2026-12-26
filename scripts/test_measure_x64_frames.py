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

    def test_rejects_missing_windows_and_stale_history(self):
        for data in ("", window(0), window(1) + window(1), window(1, 2) + window(3, 4)):
            with self.assertRaises(ValueError):
                summarize(data)


if __name__ == "__main__":
    unittest.main()
