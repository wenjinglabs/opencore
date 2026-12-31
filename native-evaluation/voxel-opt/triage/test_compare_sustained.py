"""Controlled synthetic paired source-report bounds (not a phone test)."""
import copy,json,tempfile,unittest
from pathlib import Path
import compare_sustained as c
from test_sustained_triage import Sustained
from triage import Invalid
class Pairing(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
    Sustained.setUpClass()
    cls.a=copy.deepcopy(Sustained.rows[0])
    cls.a["scope"].update(world_storage="legacy_vxl1",renderer_path="original_baseline")
    cls.b=copy.deepcopy(cls.a);cls.b["scope"]["renderer_path"]="packed_experimental"
    # Exact constant histogram is an exact clipped bin value.
    metric=cls.b["timing"]["callback_work_wall"]
    for k in list(metric):
        if k!="count":metric[k]=900000
 def files(self,d,n):
    pairs=[]
    for i in range(n):
        fa=d/f"private_baseline{i}";fb=d/f"private_candidate{i}"
        fa.write_text(json.dumps(self.a));fb.write_text(json.dumps(self.b));pairs.append((fa,fb))
    return pairs
 def test_exact_bounds_and_unavailable(self):
    with tempfile.TemporaryDirectory()as td:
        pairs=self.files(Path(td),5);result=c.compare(pairs,"renderer")
        m=result["measurements"]["callback_work_wall"]["p99"]
        self.assertEqual(m["median_relative_change_millipercent_bracket"],[-10000,-10000])
        self.assertEqual(m["at_least_5pct_lower_pairs"],5)
        self.assertEqual(result["measurements"]["gl_thread_cpu"]["p95"]["ready_pair_count"],0)
        self.assertFalse(result["automatic_adoption"]);self.assertNotIn("private",json.dumps(result))
 def test_reject_duplicate_and_unmatched(self):
    with tempfile.TemporaryDirectory()as td:
        d=Path(td);pairs=self.files(d,5)
        with self.assertRaises(Invalid):c.compare(pairs[:4],"renderer")
        with self.assertRaises(Invalid):c.compare([pairs[0]]*5,"renderer")
        with self.assertRaises(Invalid):c.compare(pairs,"version")
        altered=copy.deepcopy(self.b);altered["scope"]["surface_width_px"]=721
        pairs[-1][1].write_text(json.dumps(altered))
        with self.assertRaises(Invalid):c.compare(pairs,"renderer")
if __name__=="__main__":unittest.main()
