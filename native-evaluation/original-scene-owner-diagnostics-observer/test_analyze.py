#!/usr/bin/env python3
import copy,json,tempfile,unittest
from pathlib import Path
import analyze
R=Path(__file__).resolve().parent/'results'/'report.jsonl'
class DiagnosticsReport(unittest.TestCase):
 @classmethod
 def setUpClass(cls):cls.rows=analyze.read(R)
 def test_valid(self):
  report=analyze.validate(R)
  self.assertEqual(report['invalid_windows'],10)
  self.assertEqual([x['successful_operations']for x in report['valid_windows']],[16,16])
  self.assertEqual([x['accepted_swaps']for x in report['valid_windows']],[6,6])
 def reject(self,x):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_text(''.join(json.dumps(v,separators=(',',':'))+'\n'for v in x))
   with self.assertRaises((ValueError,TypeError,KeyError)):analyze.validate(p)
 def mutate(self,index,path,v):
  rows=copy.deepcopy(self.rows);o=rows[index]
  for p in path[:-1]:o=o[p]
  o[path[-1]]=v;self.reject(rows)
 def test_privacy_and_chain(self):
  for i,p,v in [(0,['report','owner_id'],1),(0,['report','source_sequence'],1),(0,['report','device'],'fake'),
   (0,['report','accepted_swaps'],7),(0,['report','distinct_source_fronts'],6),(0,['report','successful_operations'],17),
   (0,['report','timing','all','wall','samples'],15),(0,['report','window_owner_thread_cpu_ns'],0),
   (1,['report','window_wall_ns'],471),(1,['report','timing','draw','wall','p99_nearest_rank_ns'],11),
   (1,['report','cache_draws'],1),(1,['report','named_bytes','sampled_current_max','private_attachments_logical'],1),
   (2,['report','accepted_swaps'],1),(2,['report','status'],'ok'),(3,['report','reason'],'clock'),
   (7,['report','reason'],'receipt'),(8,['report','named_bytes'],{}),(-1,['actual_ui_receipts_taken'],72),(-1,['invalid_windows'],9)]:
   with self.subTest(field=p):self.mutate(i,p,v)
 def test_partial_duplicate(self):
  self.reject(self.rows[:-1]);self.reject(self.rows[:1]+self.rows[2:]);self.reject(self.rows[:1]+[self.rows[1]]+self.rows[1:])
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(R.read_bytes().replace(b'"schema_version":1',b'"schema_version":1,"schema_versi\\u006fn":1',1))
   with self.assertRaises(ValueError):analyze.validate(p)
 def test_bound(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(b'x'*(128*1024+1))
   with self.assertRaises(ValueError):analyze.validate(p)
if __name__=='__main__':unittest.main()
