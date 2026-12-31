#!/usr/bin/env python3
"""Check balanced pairs, exact work/identity and requested-memory records."""
import csv,json,re,statistics
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results'
CASES={'small':(3,6),'shared_product':(50,770),'wide_max':(8,1024),'overlap_anchor':(66,258),'exactish':(66,66)}
PATH=('expanded','compact')
def rows(name):
    with (R/name).open() as f:return list(csv.DictReader(f))
def dec(x):return round(float(x),6)
def metrics(a,b):
    assert len(a)==len(b)==12 and all(a) and all(b)
    p=[Fraction(100*(x-y),y)for x,y in zip(a,b)]
    return {'expanded_median_ns':dec(statistics.median(b)),'compact_median_ns':dec(statistics.median(a)),'expanded_p95_nearest_rank_ns':max(b),'compact_p95_nearest_rank_ns':max(a),'paired_median_change_pct':dec(statistics.median(p)),'paired_max_change_pct':dec(max(p)),'wins':sum(x<y for x,y in zip(a,b)),'ties':sum(x==y for x,y in zip(a,b))}
def main():
    out={'lookup':{},'build':{},'memory':{},'note':'Paired CPU/wall ratio medians, 12 samples/affinity/group; P95 nearest rank=max. Requested heap only, not physical RSS. Same complete authority validation for both compiles; opt-in study.'}
    mem={};identities={};seen={}
    for x in rows('alloc.csv'):
        c,p=x['case'],x['path'];assert c in CASES and p in PATH and (c,p)not in mem
        assert (int(x['logical_count']),int(x['expanded_count']))==CASES[c]
        m={k:int(x[k])for k in ('registry_bytes','name_bytes','rule_bytes','tag_record_bytes','tag_member_bytes','index_or_mapping_bytes','retained_requested','peak_requested','build_allocs','build_reallocs','lookup_allocs','lookup_reallocs','net_after_drop')}
        assert m['retained_requested']==sum(m[k]for k in ('registry_bytes','name_bytes','rule_bytes','tag_record_bytes','tag_member_bytes','index_or_mapping_bytes'))
        assert m['peak_requested']>=m['retained_requested']>0 and m['lookup_allocs']==m['lookup_reallocs']==m['net_after_drop']==0
        if p=='expanded':assert m['tag_member_bytes']==m['tag_record_bytes']==0
        mem[c,p]=m
    assert len(mem)==10
    for c in CASES:
        a,b=mem[c,'compact'],mem[c,'expanded'];assert a['peak_requested']==b['peak_requested']
        out['memory'][c]={'expanded':b,'compact':a,'retained_change_pct':dec(Fraction(100*(a['retained_requested']-b['retained_requested']),b['retained_requested']))}
    for cpu in (5,8):
        for op in ('lookup','build'):
            raw=rows(f'{op}{cpu}.csv');assert len(raw)==(480 if op=='lookup' else 120)
            for case,(logical,expanded)in CASES.items():
                cases=[(mode,match)for mode in ('local','mixed')for match in ('scan','indexed')] if op=='lookup'else[(None,None)]
                for mode,match in cases:
                    d=[x for x in raw if x['case']==case and (op=='build'or(x['mode'],x['match_path'])==(mode,match))]
                    assert len(d)==24;order=Counter();g={p:[]for p in PATH}
                    for i in range(12):
                        q=[x for x in d if int(x['group'])==i];assert len(q)==2;tag=q[0]['order'];order[tag]+=1;assert tag in ('AB','BA')and all(x['order']==tag for x in q)
                        assert [x['path']for x in q]==list(PATH if tag=='AB'else reversed(PATH))
                        for x in q:
                            p=x['path'];g[p].append(x);assert (int(x['logical_count']),int(x['expanded_count']))==(logical,expanded)
                            assert int(x['retained_requested'])==mem[case,p]['retained_requested']
                            scope=(x['authority_fp'],x['logical_fp']);assert all(re.fullmatch(r'[a-f0-9]{64}',y)for y in scope) and identities.setdefault(case,scope)==scope
                            if op=='lookup':
                                work=(x['queries'],x['hits'],x['digest']);assert seen.setdefault((case,mode),work)==work and int(x['queries'])==8192 and 0<=int(x['hits'])<=8192 and re.fullmatch(r'[a-f0-9]{16}',x['digest'])
                                if mode=='local':assert int(x['hits'])==8192
                    assert order=={'AB':6,'BA':6}
                    key=f'cpu{cpu}/{case}'+(f'/{mode}/{match}'if op=='lookup'else'')
                    out[op][key]={clock:metrics([int(x[f'{clock}_ns'])for x in g['compact']],[int(x[f'{clock}_ns'])for x in g['expanded']])for clock in('cpu','wall')}
                    if op=='lookup':out[op][key]['work']={k:g['expanded'][0][k]for k in('queries','hits','digest')}
    out['identities']=identities
    (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
    print('PASS 1200 rows /600 balanced paired groups,100 CPU/wall stats,10 allocator rows')
    for c in CASES:
        print(c,'memory',out['memory'][c]['retained_change_pct'],mem[c,'expanded']['retained_requested'],mem[c,'compact']['retained_requested'],'compile peak',mem[c,'compact']['peak_requested'])
        for cpu in (5,8):
            for mode in ('local','mixed'):
                for match in ('scan','indexed'):
                    st=out['lookup'][f'cpu{cpu}/{c}/{mode}/{match}']['cpu']
                    print(cpu,mode,match,st['paired_median_change_pct'],st['wins'],st['paired_max_change_pct'],st['expanded_median_ns']/8192,st['compact_median_ns']/8192)
            st=out['build'][f'cpu{cpu}/{c}']['cpu'];print(cpu,'compile',st['paired_median_change_pct'],st['wins'],st['paired_max_change_pct'])
if __name__=='__main__':main()
