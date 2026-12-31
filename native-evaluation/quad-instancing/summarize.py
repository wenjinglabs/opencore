#!/usr/bin/env python3
"""Validate complete AB/BA CSV and report paired CPU and pooled tail metrics."""
import csv,collections,statistics as st,math,sys,json
rows=list(csv.DictReader(open(sys.argv[1],newline="")))
expected_cases=['terrain','empty','solid','sparse','noisy','checkerboard','interior_edit','seam_edit']
by=collections.defaultdict(list)
for r in rows:
    assert r['case'] in expected_cases and r['variant'] in ('A','B')
    assert int(r['cpu_ns'])>0 and int(r['wall_ns'])>0
    by[r['case'],int(r['pair']),r['variant']].append(r)
def q(xs,f):
    return sorted(xs)[math.ceil(len(xs)*f)-1]
def pct(a,b):return round(100*(b/a-1),2)
result={}
for case in expected_cases:
    pairs=sorted(p for c,p,v in by if c==case and v=='A')
    assert pairs==list(range(len(pairs))) and len(pairs)%2==0
    changes=[]; ac=[];bc=[];aw=[];bw=[];outputs=set();sizes=set(); rebuilds=set()
    for pair in pairs:
        a,b=by[case,pair,'A'],by[case,pair,'B']
        assert len(a)==len(b)>0
        order='AB' if pair%2==0 else 'BA'
        for i,(x,y) in enumerate(zip(a,b)):
            assert x['order']==y['order']==order and int(x['iter'])==int(y['iter'])==i
            for k in ('rebuilds','final_vertices','final_digest'):
                assert x[k]==y[k],(case,pair,i,k)
            outputs.add(tuple(x[k] for k in ('final_vertices','final_digest')))
            aa,bb=int(x['final_live_bytes']),int(y['final_live_bytes'])
            assert aa==3*bb and aa==int(x['final_vertices'])*4
            sizes.add((aa,bb,int(x['final_capacity_bytes']),int(y['final_capacity_bytes'])))
            rebuilds.add(int(x['rebuilds']))
        xs=[int(x['cpu_ns']) for x in a];ys=[int(y['cpu_ns']) for y in b]
        ac.extend(xs);bc.extend(ys);aw.extend(int(x['wall_ns']) for x in a);bw.extend(int(y['wall_ns']) for y in b)
        changes.append(pct(sum(xs),sum(ys)))
    assert len(outputs)==1 and len(sizes)==1
    vertices,digest=outputs.pop();a_live,b_live,a_cap,b_cap=sizes.pop()
    result[case]=dict(pairs=len(pairs),calls_per_variant=len(ac),cpu_median_ns=[st.median(ac),st.median(bc)],paired_sum_cpu_median_pct=round(st.median(changes),2),
       faster_pairs=sum(v<0 for v in changes),cpu_p95_ns=[q(ac,.95),q(bc,.95)],cpu_p99_ns=[q(ac,.99),q(bc,.99)],
       cpu_p99_pct=pct(q(ac,.99),q(bc,.99)),wall_p99_ns=[q(aw,.99),q(bw,.99)],wall_p99_pct=pct(q(aw,.99),q(bw,.99)),
       final_vertices=int(vertices),live_bytes=[a_live,b_live],capacity_bytes=[a_cap,b_cap],digest=digest,rebuilds=sorted(rebuilds))
assert len(rows)==sum(2*d['calls_per_variant'] for d in result.values())
print(json.dumps(result,indent=2))
