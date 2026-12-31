#!/usr/bin/env python3
"""Independent synthetic mutations of complete authored host raw logs."""
import copy,json,tempfile,unittest
from pathlib import Path
import analyze
R=Path(__file__).resolve().parent/'results'
class StableReport(unittest.TestCase):
 @classmethod
 def setUpClass(cls):cls.r=analyze.read(R/'forward.jsonl')
 def rejected(self,data):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_text(''.join(json.dumps(x,separators=(',',':'))+'\n'for x in data))
   with self.assertRaises((ValueError,TypeError,KeyError)):analyze.validate(p)
 def test_complete(self):
  for name,order in [('forward',[0,1,2,3]),('reverse',[3,2,1,0])]:
   s=analyze.validate(R/(name+'.jsonl'));self.assertEqual(s['order'],order)
   self.assertEqual([x['summary']['mode_selections']for x in s['runs']],[49,24,1,1])
   self.assertEqual([x['rapid_epochs_le_3_completed_draws']['frames']for x in s['runs']],[66]*4)
 def test_mutations(self):
  tests=[(0,'schema',True),(0,'order',[0,1,1,3]),(0,'scope','physical_android'),
         (1,'epoch',3),(1,'sequence',False),(1,'mode','bad'),(1,'cpu_ns',0),(1,'wall_ns',-1),
         (1,'policy','stable3'),(1,'hits',24),(1,'rust_live_after',1),
         (291,'policy','immediate'),(291,'mode','cache'), # first stable draw is in probation
         (290,'mode_selections',48),(580,'draw_cpu_ns',0),(580,'cache_gpu_peak',1048577),
         (580,'rust_ready_delta_peak',0),(580,'service_rust_close_exact',1),
         (-1,'admission_contract_complete',32),(-1,'status','partial')]
  for index,key,value in tests:
   with self.subTest(index=index,key=key):
    rows=copy.deepcopy(self.r);rows[index][key]=value;self.rejected(rows)
 def test_partial_and_duplicate(self):
  self.rejected(self.r[:-1]);self.rejected(self.r[:1]+self.r[2:]);self.rejected(self.r[:1]+[self.r[1]]+self.r[1:])
 def test_escaped_duplicate_key(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes((R/'forward.jsonl').read_bytes().replace(b'"schema":1',b'"schema":1,"sch\\u0065ma":1',1))
   with self.assertRaises(ValueError):analyze.validate(p)
 def test_bound(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(b'x'*(analyze.MAX_FILE+1))
   with self.assertRaises(ValueError):analyze.validate(p)
if __name__=='__main__':unittest.main()
