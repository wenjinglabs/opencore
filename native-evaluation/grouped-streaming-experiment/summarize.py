#!/usr/bin/env python3
"""Verify exact stable work and digest, summarize paired measurements."""
import csv, statistics as s, pathlib, sys, math
base=pathlib.Path(__file__).resolve().parent
files=[pathlib.Path(p) for p in sys.argv[1:]] or [base/'results'/'bench6.csv',base/'results'/'bench7.csv']
print('file,width,case,metric,median_A_us_frame,median_B_us_frame,paired_change_pct,batch_p90_A_us_frame,batch_p90_B_us_frame,B_wins_of_12')
for path in files:
    rows=list(csv.DictReader(path.open()))
    assert len(rows)==120
    keys=list(dict.fromkeys((r['candidate'],r['case']) for r in rows))
    assert keys==[(w,c) for w in ('group2','group4') for c in ('stable','edit','seam','shift_x','shift_z')]
    for key in keys:
        g=[r for r in rows if (r['candidate'],r['case'])==key]
        assert len(g)==12 and all(r['base']=='section' and int(r['pair'])==i and r['order']==('AB' if i%2==0 else 'BA') for i,r in enumerate(g))
        assert len({r['digest'] for r in g})==1
        for name in ('frames','a_rebuild','b_rebuild','a_upload_bytes','b_upload_bytes','a_draws','b_draws','a_hits','b_hits','a_cpu_mesh','b_cpu_mesh','a_gpu','b_gpu','a_metadata','b_metadata'):
            assert len({r[name] for r in g})==1
        assert int(g[0]['a_gpu'])==int(g[0]['b_gpu']) and int(g[0]['b_draws'])<int(g[0]['a_draws'])
        assert int(g[0]['a_hits'])+int(g[0]['a_rebuild'])==25*int(g[0]['frames'])
        assert int(g[0]['b_hits'])+int(g[0]['b_rebuild'])==25*int(g[0]['frames'])
        for m in ('cpu','wall'):
            a,b=([int(r[k+'_'+m+'_ns'])/(int(r['frames'])*1000) for r in g] for k in 'ab')
            assert min(a+b)>0
            p90=lambda a: sorted(a)[math.ceil(len(a)*.9)-1]
            print(f'{path.name},{key[0]},{key[1]},{m},{s.median(a):.1f},{s.median(b):.1f},{(s.median([y/x for x,y in zip(a,b)])-1)*100:.1f},{p90(a):.1f},{p90(b):.1f},{sum(y<x for x,y in zip(a,b))}')
