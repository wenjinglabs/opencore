import unittest,tempfile
from pathlib import Path
import present_stats as p
L="SurfaceView[io.opencore.voxelpreview/io.opencore.voxelpreview.MainActivity]@0(BLAST)#31"
def hist(counts):
    return " ".join(f"{k}ms={counts.get(k,0)}"for k in p.BUCKETS)
def rec(name=L,counts={16:90,34:5,1000:5},total=101,label="present2present"):
    return f"\nlayerName = {name}\npackageName = io.opencore.voxelpreview\ntotalFrames = {total}\n{label} histogram is as below:\n"+hist(counts)+"\n"
def full(*s):return "SurfaceFlinger TimeStats:\npresentToPresent histogram is as below:\n"+hist({1:10000})+"\n"+"".join(s)
class PresentStats(unittest.TestCase):
    def test_exact_layer_and_bins(self):
        r=p.parse(full(rec("Other UI",counts={1:10},total=11),rec()),L,"MainActivity")
        self.assertEqual(r["interval_count"],100)
        self.assertEqual(r["p50"]["integer_delta_ms_lower"],16)
        self.assertEqual(r["p95"]["bucket_label_ms"],34)
        self.assertEqual(r["p99"]["integer_delta_ms_lower"],951)
        self.assertIsNone(r["p99"]["integer_delta_ms_upper"])
        self.assertEqual(r["last_bucket_saturated_count"],5)
        self.assertNotIn("Other UI",str(r))
        self.assertEqual(r["p90"]["bucket_label_ms"],16)
        d=rec().replace("present2present histogram","averageFPS = 15.129\npresent2present histogram")
        self.assertEqual(p.parse(full(d),L,"MainActivity")["bucket_derived_average_fps_reported"],"15.129")
        with self.assertRaises(p.Invalid):p.parse(full(d.replace("15.129","90.000")),L,"MainActivity")
    def test_ambiguity_rejected(self):
        for d in [full(rec(),rec()),full(rec(L+"extra")),full(),full(rec().replace("packageName = io.opencore.voxelpreview","packageName = other")),full(rec(total=99)),full(rec(counts={})),full(rec(label="present2presentDelta")),full(rec().replace("1ms=0","1ms=-1",1)),full(rec().replace("34ms=5","35ms=5")),full(rec()+rec().split("totalFrames")[1])]:
            with self.subTest(d=d[:100]),self.assertRaises(p.Invalid):p.parse(d,L,"MainActivity")
    def test_malformed_extra_and_private_suffix(self):
        for d in [rec().replace("totalFrames = 101","totalFrames = 101\ntotalFrames = 99999999999"),
                  rec().replace("packageName = io.opencore.voxelpreview","packageName = io.opencore.voxelpreview\npackageName = "),
                  rec()+"0ms=0 BAD\n",rec()+"\n34ms=1\n",rec()+"34ms=\n",rec().replace("totalFrames = 101","layerName = \ntotalFrames = 101"),rec().replace("totalFrames = 101","layerName = "+"x"*513+"\ntotalFrames = 101"),
                  rec()+"present2present histogram is as below: extra\n",
                  rec().replace("totalFrames = 101","totalFrames = 101\naverageFPS = invalid")]:
            with self.subTest(d=d[:100]),self.assertRaises(p.Invalid):p.parse(full(d),L,"MainActivity")
        bad=L+" PRIVATE_NAME"
        with self.assertRaises(p.Invalid):p.parse(full(rec(bad)),bad,"MainActivity")
    def test_vendor_spelling_and_wrap(self):
        d=rec(label="presentToPresent").replace(" 34ms=","\n34ms=")
        self.assertEqual(p.parse(full(d),L,"MainActivity")["interval_count"],100)
    def test_bad_identity(self):
        for name,act in [(L,"LauncherActivity"),(L,"TypedSectionViewerActivity"),("SurfaceView[other/MainActivity]", "MainActivity")]:
            with self.assertRaises(p.Invalid):p.parse(full(rec(name)),name,act)
    def test_file_type(self):
        with tempfile.TemporaryDirectory()as d:
            a=Path(d)/"a";a.write_text(full(rec()));self.assertIn(L,p.read(a))
            link=Path(d)/"link";link.symlink_to(a)
            with self.assertRaises(OSError):p.read(link)
            with self.assertRaises((OSError,p.Invalid)):p.read(Path(d))
if __name__=="__main__":unittest.main()
