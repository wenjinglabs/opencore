#!/usr/bin/env python3
"""Exact pairing/work/bytes checks and complete CPU/wall ratios."""
from pathlib import Path
import csv,json,statistics,re
from collections import Counter
from fractions import Fraction
R=Path(__file__).resolve().parent/'results'
CASES={'small':147,'medium':1139,'max':4211}
MODES=('uniform_air','builtin_mix','local_palette','wide_mix','late_unmapped')
INDEX=('sorted','direct');PATH=('parse','raw_codec')
def rows(name):
    with (R/name).open() as f:return list(csv.DictReader(f))
def dec(x):return round(float(x),6)
def stats(a,b):
    assert len(a)==len(b)==12 and all(a) and all(b)
    z=[Fraction(100*(x-y),y) for x,y in zip(a,b)]
    return {'parse_median_ns':dec(statistics.median(b)),'raw_codec_median_ns':dec(statistics.median(a)),
            'parse_p95_nearest_rank_ns':max(b),'raw_codec_p95_nearest_rank_ns':max(a),
            'paired_median_change_pct':dec(statistics.median(z)),'paired_max_change_pct':dec(max(z)),
            'wins':sum(x<y for x,y in zip(a,b)),'ties':sum(x==y for x,y in zip(a,b))}
def main():
    out={'timing':{},'memory':{},'note':'12 complete paired groups per affinity/case/index/mode; P95 nearest rank is maximum of12. Requested heap is additional operation allocations over preexisting input/plan/registries; excludes allocator overhead, stack, RSS. Complete conversion only, no actual game or ARM speed.'}
    keys=('state_rows','sections','cells','successes','refusals','distinct_sum','rewritten','source_bytes','target_bytes','digest','plan_fp')
    stable={};fprints={}
    for affinity in (5,8):
        data=rows(f'host{affinity}.csv');assert len(data)==720
        for case,ns in CASES.items():
            for ix in INDEX:
                for mode in MODES:
                    d=[x for x in data if (x['case'],x['index'],x['mode'])==(case,ix,mode)]
                    assert len(d)==24
                    group={p:[] for p in PATH};order=Counter()
                    for g in range(12):
                        q=[x for x in d if int(x['group'])==g];assert len(q)==2
                        tag=q[0]['order'];order[tag]+=1;assert tag in ('AB','BA') and all(x['order']==tag for x in q)
                        assert [x['path'] for x in q]==list(PATH if tag=='AB' else reversed(PATH))
                        for x in q:
                            group[x['path']].append(x);v=tuple(x[k] for k in keys);assert stable.setdefault((case,mode),v)==v
                            assert int(x['state_rows'])==ns and int(x['sections'])==8 and int(x['cells'])==32768 and int(x['source_bytes'])==65984
                            failure=mode=='late_unmapped';assert int(x['successes'])==(0 if failure else 8) and int(x['refusals'])==(8 if failure else 0)
                            assert int(x['target_bytes'])==(0 if failure else 65984);assert 0<=int(x['rewritten'])<=(0 if failure else 32768)
                            assert 8<=int(x['distinct_sum'])<=8*min(4096,ns) and re.fullmatch(r'[a-f0-9]{16}',x['digest'])
                            assert fprints.setdefault(case,x['plan_fp'])==x['plan_fp'] and re.fullmatch(r'[a-f0-9]{64}',x['plan_fp'])
                            assert int(x['cpu_ns'])>0 and int(x['wall_ns'])>0
                    assert order=={'AB':6,'BA':6}
                    result={clock:stats([int(x[f'{clock}_ns']) for x in group['raw_codec']],[int(x[f'{clock}_ns']) for x in group['parse']]) for clock in ('cpu','wall')}
                    result['work']={k:group['parse'][0][k] for k in keys};out['timing'][f'cpu{affinity}/{case}/{ix}/{mode}']=result
    data=rows('alloc.csv');assert len(data)==60;allmem={}
    for x in data:
        case,ix,mode,p=(x[k] for k in ('case','index','mode','path'))
        assert (case in CASES and ix in INDEX and mode in MODES and p in PATH)
        assert int(x['state_rows'])==CASES[case];success=int(x['success']);assert success==int(mode!='late_unmapped')
        m={k:int(x[k]) for k in ('retained_requested','peak_requested','allocs','reallocs','net_after_drop')}
        assert m['retained_requested']==8248*success and m['net_after_drop']==0 and m['peak_requested']>=m['retained_requested']
        assert (case,ix,mode,p) not in allmem;allmem[case,ix,mode,p]=m
        if p=='raw_codec':
            assert m['allocs']==(4 if success else 2) and m['reallocs']==0
            assert m['peak_requested']==(32880 if success else 16440)
        assert m==allmem.get((case,'sorted',mode,p),m)
    for case in CASES:
        for mode in MODES:
            a,b=allmem[case,'direct',mode,'raw_codec'],allmem[case,'direct',mode,'parse']
            out['memory'][f'{case}/{mode}']={'raw_codec':a,'parse':b,'peak_change_pct':dec(Fraction(100*(a['peak_requested']-b['peak_requested']),b['peak_requested']))}
    (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
    print('PASS 1440 rows/720 balanced pairs,120 CPU/wall stats,60 allocator rows exact requested peaks')
    for case in CASES:
        for mode in MODES:
            print(case,mode,'mem',out['memory'][f'{case}/{mode}'])
            for ix in INDEX:
                for affinity in (5,8):
                    m=out['timing'][f'cpu{affinity}/{case}/{ix}/{mode}']['cpu']
                    print(ix,affinity,'CPU',m['paired_median_change_pct'],m['wins'],m['paired_max_change_pct'],'ns/sec',m['parse_median_ns']/8,m['raw_codec_median_ns']/8)
if __name__=='__main__':main()
