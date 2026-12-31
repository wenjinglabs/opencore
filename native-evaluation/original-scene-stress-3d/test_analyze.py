#!/usr/bin/env python3
"""Source checked against actual authored stress logs; mutations never attestation."""
import copy,json,tempfile,unittest
from pathlib import Path
import analyze
R=Path(__file__).resolve().parent/'results'
class StressReport(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.h=R/'high-first.jsonl';cls.l=R/'low-first.jsonl'
  cls.rows=analyze.read(cls.h)
 def reject(self,records):
  with tempfile.TemporaryDirectory() as d:
   p=Path(d)/'test.jsonl'
   p.write_text(''.join(json.dumps(x,separators=(',',':'))+'\n'for x in records))
   with self.assertRaises((ValueError,TypeError,KeyError)):analyze.validate(p)
 def test_exact_logs(self):
  a,b=analyze.validate(self.h),analyze.validate(self.l)
  self.assertEqual(a['policy_order'],list(analyze.CAPS))
  self.assertEqual(b['policy_order'],list(reversed(analyze.CAPS)))
  self.assertEqual(a['policies'][0]['mode_transitions'],{'cache->diagnostic':24,'diagnostic->cache':24})
 def test_mutations(self):
  cases=[(0,'schema',True),(0,'scope','android'),(0,'policy_order',[True,524288]),
         (1,'tick',1),(1,'sequence',0),(1,'epoch',2),(1,'revision',True),(1,'mode','bad'),
         (1,'sections',17),(1,'draws',19),(1,'hits',19),(1,'upload_bytes',3*1024*1024),
         (1,'cpu_ns',0),(1,'wall_ns',-1),(2,'rust_live_after',123),(2,'rust_live_before',1),
         (290,'invalid',77),(290,'draw_cpu_ns',0),(290,'mode_selections',50),
         (290,'owner_peak',319669),(290,'cache_gpu_peak',1048577),
         (290,'service_rust_close_exact',1),(-1,'status','partial'),(-1,'pose_parity_ticks',3599)]
  for index,field,value in cases:
   with self.subTest(field=field):
    rows=copy.deepcopy(self.rows);rows[index][field]=value;self.reject(rows)
 def test_drop_or_duplicate(self):
  self.reject(self.rows[:-1]);self.reject(self.rows[:1]+self.rows[2:])
  self.reject(self.rows[:1]+[self.rows[1]]+self.rows[1:])
 def test_duplicate_json_key(self):
  with tempfile.TemporaryDirectory() as d:
   p=Path(d)/'test.jsonl';raw=self.h.read_bytes();p.write_bytes(raw.replace(b'"schema":1',b'"schema":1,"schema":1',1))
   with self.assertRaises(ValueError):analyze.validate(p)
 def test_bound(self):
  with tempfile.TemporaryDirectory() as d:
   p=Path(d)/'test.jsonl';p.write_bytes(b'x'*(analyze.MAX_FILE+1))
   with self.assertRaises(ValueError):analyze.validate(p)
if __name__=='__main__':unittest.main()
