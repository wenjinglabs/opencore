#!/usr/bin/env python3
import csv,statistics as st,sys
from pathlib import Path
ph=['validate','pack','dominant','encode_crc','header','parse_crc','parse_payload','alloc','decode','terrain','other']
out=csv.writer(sys.stdout,lineterminator='\n');out.writerow(['file','case','work','metric','samples','median_total_ns_per_op']+[p+'_median_ns_per_op' for p in ph]+[p+'_median_share_pct' for p in ph])
for p in map(Path,sys.argv[1:]):
 groups={}
 for r in csv.DictReader(p.open()):groups.setdefault((r['case'],r['work']),[]).append(r)
 assert len(groups)==13
 for (case,w),rs in groups.items():
  assert len(rs)==8 and {int(r['sample']) for r in rs}==set(range(8)) and len({r['sections'] for r in rs})==1 and len({r['digest'] for r in rs})==1
  for metric in ('cpu','wall'):
   samples=[]
   for r in rs:
    total=int(r[metric+'_ns']);parts=[int(r[k+'_'+metric]) for k in ph];ops=int(r['ops'])
    assert total==sum(parts) and min(parts)>=0 and total>0 and ops==4
    samples.append([total/ops,*[x/ops for x in parts],*[100*x/total for x in parts]])
   med=[st.median(x[i] for x in samples) for i in range(len(samples[0]))]
   out.writerow([p.stem,case,w,metric,8]+[f'{x:.3f}' for x in med])
