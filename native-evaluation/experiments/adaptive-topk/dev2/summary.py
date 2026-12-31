import sys,csv,statistics as st
from collections import defaultdict
for f in sys.argv[1:]:
 rows=defaultdict(list)
 for r in csv.DictReader(open(f)):rows[r['case']].append(r)
 print(f+' (per-sample median times in ms and median paired %)')
 print('case A B C C/A% C/B% wins/A wins/B scratchC')
 for k,rr in rows.items():
  a,b,c=zip(*([int(r[t+'_ns'])/1e6 for t in 'abc'] for r in rr))
  print(k,*[f'{st.median(x):.3f}' for x in (a,b,c)],
   *[f'{st.median(((y/x)-1)*100 for x,y in zip(z,c)):+.1f}' for z in (a,b)],
   sum(y<x for x,y in zip(a,c)),sum(y<x for x,y in zip(b,c)),rr[0]['c_scratch_bytes'])
