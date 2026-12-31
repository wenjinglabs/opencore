#!/usr/bin/env python3
"""Source-only mutations of authored actual JNI generation aggregates."""
import copy,json,tempfile,unittest
from pathlib import Path
import analyze
R=Path(__file__).resolve().parent/'results'/'report.jsonl'
class LifecycleReport(unittest.TestCase):
 @classmethod
 def setUpClass(cls):cls.rows=analyze.read(R)
 def reject(self,rows):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_text(''.join(json.dumps(x,separators=(',',':'))+'\n'for x in rows))
   with self.assertRaises((ValueError,TypeError,KeyError)):analyze.validate(p)
 def test_valid(self):
  r=analyze.validate(R);self.assertEqual(r['exact_generation_records'],60)
  self.assertEqual([x['swaps']for x in r['routes']],[204,204]);self.assertEqual([x['exact_color_depth_frames']for x in r['routes']],[102,102])
 def test_invalid(self):
  cases=[(0,'schema',True),(0,'scope','physical_display'),(1,'generation',0),(1,'width',161),(1,'accepted_swaps',99),(1,'requests',0),
         (1,'swap_attempts',99),(1,'pending',True),(1,'cache_cpu_peak',524289),(1,'cache_gpu_peak',2097153),
         (1,'attachment_bytes',524288),(6,'pending',0),(31,'draws',203),(31,'pose_parity_ticks',3600),
         (31,'exact_pixel_positions',3621986),(31,'logical_rgba_read_write_bytes',1),(31,'stale_callbacks',121),(31,'resize_wall_ns',-1),
         (32,'cache_draws',1),(32,'cache_gpu_peak',1),(62,'swaps',203),(-1,'status','partial'),(-1,'held_reply_timeout_no_takeover',0)]
  # generation5 is the first pending boundary. Mutate its actual phase.
  cases[11]=(5,'pending',0)
  for index,k,v in cases:
   with self.subTest(index=index,k=k):
    r=copy.deepcopy(self.rows);r[index][k]=v;self.reject(r)
 def test_partial_duplicate(self):
  self.reject(self.rows[:-1]);self.reject(self.rows[:1]+self.rows[2:]);self.reject(self.rows[:1]+[self.rows[1]]+self.rows[1:])
 def test_duplicate_key(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(R.read_bytes().replace(b'"schema":1',b'"schema":1,"sch\\u0065ma":1',1))
   with self.assertRaises(ValueError):analyze.validate(p)
 def test_size_bound(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(b'x'*(analyze.MAX_FILE+1))
   with self.assertRaises(ValueError):analyze.validate(p)
if __name__=='__main__':unittest.main()
