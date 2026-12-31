#!/usr/bin/env python3
"""Exact workload/oracle and balanced pair gate, then diagnostic batch summaries."""
import csv, statistics, pathlib, sys, math
base=pathlib.Path(__file__).resolve().parent
files=[pathlib.Path(p) for p in sys.argv[1:]] or [base/'results'/'bench6.csv',base/'results'/'bench7.csv']
print('file,workload,metric,median_A_us_per_frame,median_B_us_per_frame,median_paired_change_pct,batch_p90_A_us_per_frame,batch_p90_B_us_per_frame,B_wins_of_12')
for file in files:
    rows=list(csv.DictReader(file.open()))
    assert len(rows)==60
    keys=list(dict.fromkeys((r['case'],r['base'],r['candidate']) for r in rows))
    assert keys==[('stable','flat','rich'),('edit','flat','rich'),('seam','flat','rich'),('shift','flat','rich'),('stable','rich','low')]
    for key in keys:
        g=[r for r in rows if (r['case'],r['base'],r['candidate'])==key]
        assert len(g)==12 and all(int(r['pair'])==i and r['order']==('AB' if i%2==0 else 'BA') for i,r in enumerate(g))
        assert len({r['digest'] for r in g})==1
        for k in ('frames','a_rebuild','b_rebuild','a_upload_bytes','b_upload_bytes','a_draws','b_draws','a_hits','b_hits','a_cpu_mesh','b_cpu_mesh','a_gpu','b_gpu'):
            assert len({r[k] for r in g})==1
        expected={
            ('stable','flat','rich'):(8,0,0,0,0,8,200,200,200),
            ('edit','flat','rich'):(8,200,40,7602048,1519488,8,200,0,160),
            ('seam','flat','rich'):(8,0,0,0,0,8,200,200,200),
            ('shift','flat','rich'):(4,100,60,3802464,2277216,4,100,0,40),
            ('stable','rich','low'):(8,0,184,0,7000704,200,200,200,16),
        }[key]
        assert tuple(int(g[0][k]) for k in ('frames','a_rebuild','b_rebuild','a_upload_bytes','b_upload_bytes','a_draws','b_draws','a_hits','b_hits'))==expected
        for metric in ('cpu','wall'):
            a,b=([int(r[axis+'_'+metric+'_ns'])/(int(r['frames'])*1000) for r in g] for axis in 'ab')
            assert min(a+b)>0
            m=statistics.median; p90=lambda a: sorted(a)[math.ceil(len(a)*.9)-1]
            print(f'{file.name},{"/".join(key)},{metric},{m(a):.1f},{m(b):.1f},{(m([y/x for x,y in zip(a,b)])-1)*100:.1f},{p90(a):.1f},{p90(b):.1f},{sum(y<x for x,y in zip(a,b))}')
