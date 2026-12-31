#!/usr/bin/env python3
import csv,statistics as st,sys
from pathlib import Path
print('affinity,case,work,variant,metric,samples,total_median_ns_per_op,fill_median_ns_per_op,encode_median_ns_per_op,admit_median_ns_per_op,other_median_ns_per_op,fill_median_share_pct,encode_median_share_pct,admit_median_share_pct,other_median_share_pct,even_wire_bytes_per_section,odd_wire_bytes_per_section')
for p in map(Path,sys.argv[1:]):
 rows=list(csv.DictReader(p.open()));pairs={};groups={}
 for r in rows:
  pairs.setdefault((r['case'],r['work'],r['pair']),[]).append(r)
  groups.setdefault((r['case'],r['work'],r['variant']),[]).append(r)
 assert len(pairs)==96 and len(groups)==24
 for key,pair in pairs.items():
  assert len(pair)==2 and {r['variant'] for r in pair}=={'B','D'} and len({r['order'] for r in pair})==1
  assert [r['variant'] for r in pair]==['B','D'] and pair[0]['order'] in ('BD','DB') # rows canonical B,D; order is actual measured execution
  for field in ['ops','even_sections','odd_sections','even_wire_bytes','odd_wire_bytes']:assert pair[0][field]==pair[1][field]
 for (case,work,v),rr in groups.items():
  assert len(rr)==8 and sum(r['order']=='BD' for r in rr)==4 and {int(r['pair']) for r in rr}==set(range(8))
  for metric in ('cpu','wall'):
   samples=[]
   for r in rr:
    fill,enc,adm=[int(r[f'{x}_even_{metric}_ns'])+int(r[f'{x}_odd_{metric}_ns']) for x in ('fill','encode','admit')]
    other=int(r[f'other_{metric}_ns']);total=int(r[f'total_{metric}_ns']);ops=int(r['ops'])
    assert total==fill+enc+adm+other and total>0 and min(fill,enc,adm,other)>=0
    samples.append([total/ops,fill/ops,enc/ops,adm/ops,other/ops,100*fill/total,100*enc/total,100*adm/total,100*other/total])
   means=[st.median(x[i] for x in samples) for i in range(9)]
   even=int(rr[0]['even_sections']);odd=int(rr[0]['odd_sections']);ew=int(rr[0]['even_wire_bytes'])/even if even else 0;ow=int(rr[0]['odd_wire_bytes'])/odd if odd else 0
   print(','.join([p.stem,case,work,v,metric,'8']+[f'{x:.3f}' for x in means]+[f'{ew:.3f}',f'{ow:.3f}']))
