#!/usr/bin/env python3
"""Exact five-way and compile triplet evidence checks."""
import csv,json,statistics,re
from collections import Counter
from fractions import Fraction
from pathlib import Path
R=Path(__file__).resolve().parent/'results';PR=R.parent.parent/'results'
CASES={'small':(3,6),'shared_product':(50,770),'wide_max':(8,1024),'overlap_anchor':(66,258),'exactish':(66,66),'overlap_wide':(50,770)}
PATH=('min_double','min_single','collision_double','collision_single','expanded')
BUILD=('min','collision','expanded')
LC=(('min_single','min_double'),('collision_double','min_double'),('collision_single','min_double'),('collision_single','collision_double'),('collision_single','expanded'),('collision_double','expanded'),('expanded','min_double'))
BC=(('collision','min'),('expanded','min'))
def rows(p):
    with p.open() as f:return list(csv.DictReader(f))
def dec(v):return round(float(v),6)
def stats(a,b):
    assert len(a)==len(b) and len(a)in(10,12)and all(a)and all(b)
    ratios=[Fraction(100*(x-y),y)for x,y in zip(a,b)]
    return {'candidate_median_ns':dec(statistics.median(a)),'baseline_median_ns':dec(statistics.median(b)),'candidate_p95_nearest_rank_ns':max(a),'baseline_p95_nearest_rank_ns':max(b),'paired_median_change_pct':dec(statistics.median(ratios)),'paired_max_change_pct':dec(max(ratios)),'wins':sum(x<y for x,y in zip(a,b)),'ties':sum(x==y for x,y in zip(a,b))}
def main():
    out={'lookup':{},'build':{},'memory':{},'anchors':{},'note':'10 balanced 5-way lookup groups /12 balanced 3-way builds. P95 nearest rank=max. Original exact pack/recipe authority; no default or runtime device claims. Requested heap not RSS.'}
    mem={};stable={};scope={};profile={};proof={}
    # Verify original five authored cases have EXACT same frozen work and
    # registry identity/retained backing as original experiment.
    prior={}
    for x in rows(PR/'lookup5.csv'):
        if x['path'] not in ('expanded','compact')or x['match_path']!='indexed':continue
        key=(x['case'],x['mode'],x['path'])
        value=tuple(x[k]for k in('logical_count','expanded_count','queries','hits','digest','authority_fp','logical_fp','retained_requested'))
        assert prior.setdefault(key,value)==value
    for x in rows(R/'alloc.csv'):
        c,p=x['case'],x['path'];assert c in CASES and p in BUILD and (c,p)not in mem
        assert (int(x['logical_count']),int(x['expanded_count']))==CASES[c]
        m={k:int(x[k])for k in('registry_bytes','name_bytes','rule_bytes','tag_record_bytes','tag_member_bytes','index_or_mapping_bytes','retained_requested','peak_requested','build_allocs','build_reallocs','lookup_allocs','lookup_reallocs','net_after_drop')}
        assert sum(m[k]for k in('registry_bytes','name_bytes','rule_bytes','tag_record_bytes','tag_member_bytes','index_or_mapping_bytes'))==m['retained_requested']
        assert m['peak_requested']>=m['retained_requested']>0 and m['lookup_allocs']==m['lookup_reallocs']==m['net_after_drop']==0
        mem[c,p]=m
    assert len(mem)==18
    for cpu in (5,8):
        for op in ('lookup','build'):
            raw=rows(R/f'{op}{cpu}.csv');lookup=op=='lookup'
            assert len(raw)==(600 if lookup else 216)
            paths=PATH if lookup else BUILD;groups=10 if lookup else 12;comps=LC if lookup else BC
            for case,(logical,expanded)in CASES.items():
                for mode in (('local','mixed')if lookup else (None,)):
                    g=[x for x in raw if x['case']==case and (not lookup or x['mode']==mode)]
                    assert len(g)==groups*len(paths)
                    pos=Counter();orders=Counter();arms={p:[]for p in paths};rows_by_tag=Counter()
                    for i in range(groups):
                        q=[x for x in g if int(x['group'])==i]
                        assert len(q)==len(paths);tag=q[0]['order'];assert all(x['order']==tag for x in q);orders[tag]+=1
                        expected=[paths[ord(ch)-65]for ch in tag];assert set(expected)==set(paths) and [x['path']for x in q]==expected
                        for j,x in enumerate(q):
                            p=x['path'];arms[p].append(x);pos[p,j]+=1
                            mp=('min'if p.startswith('min')else'collision'if p.startswith('collision')else'expanded')
                            assert (int(x['logical_count']),int(x['expanded_count']))==(logical,expanded)
                            assert int(x['retained_requested'])==mem[case,mp]['retained_requested']
                            fp=(x['authority_fp'],x['logical_fp']);assert all(re.fullmatch(r'[a-f0-9]{64}',f)for f in fp)and scope.setdefault(case,fp)==fp
                            v=tuple(int(x[k])for k in('anchor_entries','buckets','largest_bucket','squared_bucket_entries'));assert profile.setdefault((case,mp),v)==v
                            n,b,m,ss=v
                            if mp=='expanded':assert v==(0,0,0,0)
                            else:
                                assert 0<=b<=n<=expanded and 0<=m<=n and n<=ss<=n*n and ss>=m*m and n==mem[case,mp]['index_or_mapping_bytes']//8
                            pp=tuple(int(x[k])for k in('potential_occurrences','changed_anchors'));assert proof.setdefault(case,pp)==pp
                            assert 0<=pp[0]<=9*expanded and 0<=pp[1]<=logical
                            if lookup:
                                work=(x['queries'],x['hits'],x['digest']);assert stable.setdefault((case,mode),work)==work and int(x['queries'])==8192 and 0<=int(x['hits'])<=8192 and re.fullmatch(r'[0-9a-f]{16}',x['digest'])
                                if mode=='local':assert int(x['hits'])==8192
                                if case!='overlap_wide'and mp!='collision':
                                    old='compact'if mp=='min'else'expanded'
                                    val=tuple(x[k]for k in('logical_count','expanded_count','queries','hits','digest','authority_fp','logical_fp','retained_requested'));assert prior[case,mode,old]==val
                    assert all(pos[p,i]==groups//len(paths)for p in paths for i in range(len(paths)))
                    assert len(orders)==(10 if lookup else 6) and all(v==(1 if lookup else 2)for v in orders.values())
                    key=f'cpu{cpu}/{case}'+(f'/{mode}'if lookup else'')
                    out[op][key]={}
                    for p,b in comps:
                        out[op][key][f'{p}_vs_{b}']={clock:stats([int(x[f'{clock}_ns'])for x in arms[p]],[int(x[f'{clock}_ns'])for x in arms[b]])for clock in('cpu','wall')}
    for c in CASES:
        a,b,e=mem[c,'min'],mem[c,'collision'],mem[c,'expanded']
        old_profile,new_profile=profile[c,'min'],profile[c,'collision']
        potential_n,changed=proof[c]
        # Cold reindex occurs after normal compact construction, retaining
        # old index + complete incidence, selected positions, new index.
        # No additional requested backing allocations within replacement.
        n_rules=CASES[c][0]-(0 if c=='wide_max'else 2)
        reindex_peak=a['retained_requested']+8*potential_n+n_rules+8*new_profile[0]
        assert b['peak_requested']==max(a['peak_requested'],reindex_peak)
        assert e['peak_requested']==a['peak_requested']
        assert b['build_allocs']==a['build_allocs']+3 and b['build_reallocs']==a['build_reallocs']
        assert b['retained_requested']==a['retained_requested']+8*(new_profile[0]-old_profile[0])
        assert all(a[k]==b[k] for k in ('registry_bytes','name_bytes','rule_bytes','tag_record_bytes','tag_member_bytes'))
        out['memory'][c]={'min':a,'collision':b,'expanded':e,'reindex_requested_peak':reindex_peak,'collision_change_pct':dec(Fraction(100*(b['retained_requested']-a['retained_requested']),a['retained_requested']))}
        out['anchors'][c]={'min':old_profile,'collision':new_profile,'potential_occurrences':potential_n,'changed_anchors':changed}
    out['identities']=scope;(R/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
    print('PASS 1632 timed rows /384 balanced groups,384 CPU/wall statistics,18 allocator rows including complete coexistence peak; prior five exact works')
    for c in CASES:
        print(c,out['anchors'][c],out['memory'][c]['collision_change_pct'],'mem',mem[c,'min']['retained_requested'],mem[c,'collision']['retained_requested'],mem[c,'expanded']['retained_requested'],'reindex peak',out['memory'][c]['reindex_requested_peak'],'compile peak',mem[c,'collision']['peak_requested'])
        for cpu in (5,8):
            for mode in ('local','mixed'):
                v=out['lookup'][f'cpu{cpu}/{c}/{mode}']
                print(cpu,mode,[(k,round(v[k]['cpu']['paired_median_change_pct'],2),v[k]['cpu']['wins'],round(v[k]['cpu']['paired_max_change_pct'],2))for k in v])
            v=out['build'][f'cpu{cpu}/{c}']['collision_vs_min']['cpu'];print(cpu,'build',v['paired_median_change_pct'],v['paired_max_change_pct'])
if __name__=='__main__':main()
