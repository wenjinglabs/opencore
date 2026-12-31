#!/usr/bin/env python3
"""Verify raw synthetic lifecycle results and summarize paired ns/change."""
import csv, json, statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path
ROOT=Path(__file__).resolve().parent/'results'
CASES={'sparse_dense_revert':(7,2),'hysteresis_band':(14,2),'sparse_only':(14,0),'dense_first_burst':(3,1),'short_wide_cycles':(9,8)}
PATHS=('flat','grouped','adaptive')
LETTERS=dict(zip('ABC',PATHS))
MATCH=('edits','reads','boundaries','final_entries','final_revision','digest','wire_bytes')
POLICY=('switches','density_gates','no_gain','refusals','final_rep','final_backing','peak_boundary_logical')
PHASES=('edit','encode','select')
def rows(name):
    with (ROOT/name).open() as f:return list(csv.DictReader(f))
def pct(a,b): return Fraction(100*(a-b),b)
def dec(v):return round(float(v),6)
def stats(a,b):
    assert len(a)==len(b)==12 and all(b)
    r=[pct(x,y) for x,y in zip(a,b)]
    return dict(a_median_ns=dec(statistics.median(a)),b_median_ns=dec(statistics.median(b)),a_p95_nearest_rank_ns=max(a),b_p95_nearest_rank_ns=max(b),paired_median_change_pct=dec(statistics.median(r)),paired_max_change_pct=dec(max(r)),a_cpu_or_wall_wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def verify_boundaries():
    raw=rows('boundaries.csv');assert len(raw)==sum(n for n,_ in CASES.values());out={}
    for case,(n,switches) in CASES.items():
        rs=[x for x in raw if x['case']==case];assert len(rs)==n and [int(x['index']) for x in rs]==list(range(n));assert rs[0]['before']=='Flat'
        count=Counter();maxpeak=0
        for i,x in enumerate(rs):
            if i:assert x['before']==rs[i-1]['after'] and int(x['revision'])>=int(rs[i-1]['revision'])
            old,new,held,peak,target,needed,entries,sections=(int(x[k]) for k in ('old_backing','new_backing','caller_reserved','peak_boundary','target_estimate','required_peak','entries','sections'))
            assert sections<=entries<=16384 and held==108+12*entries
            assert target==(32*sections+4*entries if x['before']=='Flat' else 16*entries) and needed==old+held+target
            eligible=(sections>0 and entries>=sections*8) if x['before']=='Flat' else entries<=sections*4
            gain=target<old and 100*target<=75*old
            expected='Some(DensityGate)' if not eligible else 'Some(NoGain)' if not gain else 'Some(Switched)'
            assert x['reason']==expected
            if expected=='Some(Switched)':assert x['before']!=x['after'] and new==target and peak==needed
            else:assert x['before']==x['after'] and new==old and peak==old+held
            count[expected]+=1;maxpeak=max(maxpeak,peak)
        assert count['Some(Switched)']==switches
        out[case]=dict(switches=switches,density_gates=count['Some(DensityGate)'],no_gain=count['Some(NoGain)'],refusals=0,peak_boundary_logical=maxpeak)
    return out
def main():
    boundaries=verify_boundaries();alloc=rows('alloc.csv');assert len(alloc)==15
    mem={(x['case'],x['path']):x for x in alloc};assert set(mem)=={(c,p) for c in CASES for p in PATHS}
    stable={};answer={'cases':{},'memory':{},'notes':'Host thread CPU and wall; nearest-rank p95 of 12 is max. Paired % uses matching group, not ratio of medians. Memory is requested heap backing, not RSS.'}
    for affinity in (5,8):
        data=rows(f'host{affinity}.csv');assert len(data)==180
        for case,(n,switches) in CASES.items():
            groups={g:[x for x in data if x['case']==case and int(x['group'])==g] for g in range(12)}
            positions=Counter();orders=Counter();ordered={p:[] for p in PATHS}
            for group,rr in groups.items():
                assert len(rr)==3 and len({x['order'] for x in rr})==1;label=rr[0]['order'];orders[label]+=1
                assert [x['path'] for x in rr]==[LETTERS[k] for k in label]
                for pos,x in enumerate(rr):
                    p=x['path'];positions[p,pos]+=1;ordered[p].append(x)
                    assert all(x[k]==rr[0][k] for k in MATCH) and int(x['boundaries'])==n
                    key=case,p;vv=tuple(x[k] for k in MATCH+POLICY)
                    assert stable.setdefault(key,vv)==vv
                    m=mem[key]
                    for k in ('digest','boundaries','switches','density_gates','no_gain','refusals','final_rep','final_backing'):assert m[k]==x[k]
                    assert int(m['peak_boundary_requested'])==int(x['peak_boundary_logical'])<=int(m['peak_requested']) and int(m['net_after_drop'])==0
                    if p=='adaptive':
                        for k,v in boundaries[case].items():assert int(x[k])==v
                        assert int(m['switch_reallocs'])==0
                        assert int(x['select_cpu_ns'])>0
                    else:
                        assert all(int(x[k])==0 for k in ('select_cpu_ns','select_wall_ns','switches','density_gates','no_gain','refusals'))
                        assert all(int(m[k])==0 for k in ('switch_allocs','switch_reallocs'))
                assert len({x['digest'] for x in rr})==1
            assert len(orders)==6 and set(orders.values())=={2} and set(positions.values())=={4} and len(positions)==9
            answer['cases'][f'cpu{affinity}/{case}']=out={}
            selector=ordered['adaptive'];out['select_cpu_median_total_ns']=dec(statistics.median(int(x['select_cpu_ns']) for x in selector));out['select_cpu_median_per_boundary_ns']=dec(Fraction(str(out['select_cpu_median_total_ns']))/n)
            for base in ('flat','grouped'):
                out[base]={}
                for clock in ('cpu','wall'):
                    for phase in ('total','edit','encode'):
                        ps=PHASES if phase=='total' else (phase,)
                        aa=[sum(int(x[f'{p}_{clock}_ns']) for p in ps) for x in selector]
                        bb=[sum(int(x[f'{p}_{clock}_ns']) for p in ps) for x in ordered[base]]
                        out[base][f'{phase}_{clock}']=stats(aa,bb)
    for case in CASES:
        answer['memory'][case]={}
        for p in PATHS:
            m=mem[case,p];answer['memory'][case][p]={k:int(m[k]) for k in ('final_backing','peak_requested','peak_boundary_requested','switch_allocs','switch_reallocs')}
    (ROOT/'summary.json').write_text(json.dumps(answer,indent=2)+'\n')
    print('PASS 360 timed rows /120 matched groups, 15 allocation rows, 47 verified boundary records')
    for case in CASES:
        print(case, 'total CPU adaptive vs flat,grouped % (wins,max; selector us)')
        for affinity in (5,8):
            o=answer['cases'][f'cpu{affinity}/{case}'];s=[o[p]['total_cpu'] for p in ('flat','grouped')]; print(affinity,[(v['paired_median_change_pct'],v['a_cpu_or_wall_wins'],v['paired_max_change_pct'],v['a_median_ns']/1000,v['b_median_ns']/1000) for v in s],o['select_cpu_median_total_ns']/1000)
        print('memory',[(p,answer['memory'][case][p]) for p in PATHS])
if __name__=='__main__':main()
