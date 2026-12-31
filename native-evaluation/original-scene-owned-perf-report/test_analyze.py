#!/usr/bin/env python3
"""Synthetic malformed reports only; strict valid/invalid schema privacy."""
import copy,json,tempfile,unittest
from pathlib import Path
import analyze
R=Path(__file__).resolve().parent/'results'/'results.jsonl'
class ReportGate(unittest.TestCase):
 @classmethod
 def setUpClass(cls):cls.rows=analyze.read(R)
 def test_exact(self):
  r=analyze.validate(R);self.assertEqual(r['invalid_cases'],35)
  self.assertEqual([x['accepted_swaps']for x in r['actual_windows']],[36,36])
  self.assertEqual([x['distinct_source_fronts']for x in r['actual_windows']],[30,30])
 def rejected(self,rows):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_text(''.join(json.dumps(x,separators=(',',':'))+'\n'for x in rows))
   with self.assertRaises((ValueError,TypeError,KeyError)):analyze.validate(p)
 def mutate(self,index,path,value):
  v=copy.deepcopy(self.rows);o=v[index]
  for k in path[:-1]:o=o[k]
  o[path[-1]]=value;self.rejected(v)
 def test_schema_privacy(self):
  for i,p,v in [(0,['report','schema_version'],True),(2,['report','requested_accepted_swaps'],257),(2,['report','operation_limit'],1025),
   (2,['report','window_limit_ns'],120000000001),(2,['report','generation'],1),(2,['report','device_model'],'synthetic'),
   (2,['report','position'],[1,2,3]),(2,['report','fps'],77),(2,['report','clock'],'display'),
   (4,['report','window_wall_ns'],1),(4,['report','accepted_swaps'],1),(4,['report','reason'],'raw secret'),(4,['report','status'],'ok'),
   (-1,['invalid_cases'],34),(-1,['status'],'partial')]:
   with self.subTest(field=p):self.mutate(i,p,v)
 def test_counts_and_caps(self):
  for i,p,v in [(2,['report','accepted_swaps'],35),(2,['report','distinct_source_fronts'],32),(2,['report','successful_operations'],104),
   (2,['report','step_operations'],31),(2,['report','draw_upload_bytes'],1),(2,['report','accepted_color_read_write_logical_bytes'],1),
   (3,['report','cache_draws'],1),(2,['report','named_bytes','sampled_current_max','owner_reserved'],147455),
   (2,['report','named_bytes','native_lifetime_peaks_observed','owner_reserved'],319669),
   (3,['report','named_bytes','native_lifetime_peaks_observed','cache_cpu'],1),
   (2,['report','named_bytes','sampled_current_max','private_attachments_logical'],1)]:
   with self.subTest(field=p):self.mutate(i,p,v)
 def test_timing(self):
  for i,p,v in [(0,['report','window_wall_ns'],467),(0,['report','timing','all','wall','sum_ns'],449),
    (0,['report','timing','present_default','wall','p99_nearest_rank_ns'],89),
    (1,['report','timing','present_default','wall','p99_nearest_rank_ns'],255),
    (1,['report','timing','draw','wall','sum_ns'],0),
    (2,['report','timing','draw','wall','samples'],31),(2,['report','timing','all','owner_thread_cpu','sum_ns'],-1),
    (2,['report','timing','present_default','wall','p95_nearest_rank_ns'],False),
    (2,['report','window_owner_thread_cpu_ns'],0)]:
   with self.subTest(field=p):self.mutate(i,p,v)
 def test_feasible_rank_sum(self):
  # 10 samples, 50th-rank=5, 95/99th=max at10. Existing
  # monotonic percentile inequality alone accepts these impossible sums.
  too_small={'samples':10,'sum_ns':20,'p50_nearest_rank_ns':10,'p95_nearest_rank_ns':20,'p99_nearest_rank_ns':20,'max_ns':20}
  too_large={'samples':10,'sum_ns':200,'p50_nearest_rank_ns':0,'p95_nearest_rank_ns':20,'p99_nearest_rank_ns':20,'max_ns':20}
  same_rank={'samples':2,'sum_ns':3,'p50_nearest_rank_ns':1,'p95_nearest_rank_ns':1,'p99_nearest_rank_ns':2,'max_ns':2}
  for r in (too_small,too_large,same_rank):
   with self.assertRaises(ValueError):analyze.metric(r,r['samples'])
  # Exact feasible boundaries for 10 samples anchored rank5=10,
  # rank10=20: min=70 (four zeros, five 10s, one20), max=150.
  r=too_small.copy()
  for v in (70,71,149,150):r['sum_ns']=v;self.assertEqual(analyze.metric(r,10),v)
  for v in (69,151):r['sum_ns']=v;self.assertRaises(ValueError,analyze.metric,r,10)
 def test_all_group_max_exact(self):
  x=self.rows[2]['report']['timing']['all']['wall']['max_ns']
  self.mutate(2,['report','timing','all','wall','max_ns'],x+1)
 def test_partial_and_duplicates(self):
  self.rejected(self.rows[:-1]);self.rejected(self.rows[:1]+self.rows[2:]);self.rejected(self.rows[:1]+[self.rows[1]]+self.rows[1:])
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(R.read_bytes().replace(b'"schema_version":1',b'"schema_version":1,"schema_versi\\u006fn":1',1))
   with self.assertRaises(ValueError):analyze.validate(p)
 def test_bound(self):
  with tempfile.TemporaryDirectory()as d:
   p=Path(d)/'bad.jsonl';p.write_bytes(b'x'*(analyze.MAX_FILE+1))
   with self.assertRaises(ValueError):analyze.validate(p)
if __name__=='__main__':unittest.main()
