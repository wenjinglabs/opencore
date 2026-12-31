#!/usr/bin/env python3
import copy,json,tempfile,unittest
from pathlib import Path
import analyze
R=Path(__file__).resolve().parent/'results'/'report.jsonl'
class Gate(unittest.TestCase):
 @classmethod
 def setUpClass(cls):cls.rows=[json.loads(x) for x in R.read_text().splitlines()]
 def test_valid(self):
  x=analyze.validate(R);self.assertEqual(x['valid_window']['accepted_swaps'],6);self.assertEqual(x['invalid_or_aborted_no_report'],7)
 def reject(self,x):
  with tempfile.TemporaryDirectory()as t:
   p=Path(t)/'report';p.write_text(''.join(json.dumps(z)+'\n'for z in x))
   with self.assertRaises((ValueError,TypeError,KeyError)):analyze.validate(p)
 def test_mutations(self):
  for i,path,v in [(0,['report','device'],'private'),(0,['report','owner_id'],3),(0,['report','accepted_swaps'],7),(0,['report','distinct_source_fronts'],5),(0,['report','successful_operations'],17),(0,['report','window_wall_ns'],531),(0,['report','window_limit_ns'],10_000_000_001),(0,['report','timing','step','wall','p99_nearest_rank_ns'],11),(0,['report','status'],'invalid'),(1,['invalid_or_aborted'],6),(1,['report'],self.rows[0]['report'])]:
   with self.subTest(path=path):
    rows=copy.deepcopy(self.rows);o=rows[i]
    for k in path[:-1]:o=o[k]
    o[path[-1]]=v;self.reject(rows)
 def test_partial_duplicate(self):
  self.reject(self.rows[:-1]);self.reject(self.rows+self.rows);self.reject(self.rows[::-1])
  with tempfile.TemporaryDirectory()as t:
   p=Path(t)/'report';p.write_bytes(R.read_bytes().replace(b'"schema_version":1',b'"schema_version":1,"schema_versi\\u006fn":1',1))
   with self.assertRaises(ValueError):analyze.validate(p)
if __name__=='__main__':unittest.main()
