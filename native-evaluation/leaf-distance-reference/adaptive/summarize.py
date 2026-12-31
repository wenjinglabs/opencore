#!/usr/bin/env python3
"""Exact four-way adaptive leaf host work, choice, pairs and memory checks."""
import csv,json,statistics
from pathlib import Path
from fractions import Fraction
from collections import Counter
R=Path(__file__).resolve().parent/'results'
CASES={'tiny_line':(9,40,8),'sparse_line65536':(65536,16,8),'sparse_clusters262144':(262144,12,8),'idle_dense65536':(65536,6,16),'dense_log_sources32768':(32768,12,8),'dense_restate32768':(32768,8,2),'medium_restate32768':(32768,12,2),'bulk_to_sparse32768':(32768,12,8)}
P=('scan','frontier','conservative','aggressive');LETTERS=dict(zip('ABCD',P));EQ=('cells','phases','edits','changed_edits','ticks','changes','digest');WORK=('visited','evaluated','peak_pending','backing_bytes','dense_ticks','input_all_ticks','next_all_ticks','edit_all_phases')
def rows(n):
 with (R/n).open() as f:return list(csv.DictReader(f))
def dec(v):return round(float(v),6)
def stat(a,b):
 assert len(a)==len(b)==12 and all(b);z=[Fraction((x-y)*100,y) for x,y in zip(a,b)]
 return dict(candidate_median_ns=dec(statistics.median(a)),baseline_median_ns=dec(statistics.median(b)),paired_median_change_pct=dec(statistics.median(z)),paired_max_change_pct=dec(max(z)),candidate_p95_nearest_rank_ns=max(a),baseline_p95_nearest_rank_ns=max(b),wins=sum(x<y for x,y in zip(a,b)),ties=sum(x==y for x,y in zip(a,b)))
def main():
 frozen=list(csv.DictReader((R.parent.parent/'results/host5.csv').open()));old={(x['case'],x['path']):tuple(x[k] for k in EQ+WORK[:4]) for x in frozen}
 ar=rows('alloc.csv');assert len(ar)==32;mem={(x['case'],x['path']):x for x in ar};assert len(mem)==32
 out={'timing':{},'work':{},'memory':{},'note':'Host paired CPU and wall incl exact old work. P95 nearest-rank max of12. Requested heap backing, not RSS.'};stable={}
 for case,(n,ph,tick) in CASES.items():
  out['memory'][case]={};words=(n+63)//64;summary=(words+63)//64
  for p in P:
   m=mem[case,p];exp=2*n+(0 if p=='scan' else 16*(words+summary));assert int(m['cells'])==n and int(m['requested'])==int(m['peak_requested'])==exp
   assert int(m['initial_allocs'])==(2 if p=='scan' else 6) and int(m['edit_tick_allocs'])==int(m['edit_tick_reallocs'])==int(m['net_after_drop'])==0;assert m['digest']==mem[case,'scan']['digest'];out['memory'][case][p]=exp
 for cpu in (5,8):
  raw=rows(f'host{cpu}.csv');assert len(raw)==384
  for case,(n,ph,tick) in CASES.items():
   rr=[x for x in raw if x['case']==case];assert len(rr)==48;orders=Counter();pos=Counter();pairs=Counter();data={p:[] for p in P}
   for g in range(12):
    grp=[x for x in rr if int(x['group'])==g];assert len(grp)==4;order=grp[0]['order'];orders[order]+=1;assert [x['path'] for x in grp]==[LETTERS[z] for z in order]
    for i,x in enumerate(grp):
     p=x['path'];assert x['order']==order;data[p].append(x);pos[p,i]+=1
     for y in grp[i+1:]:pairs[p,y['path']]+=1
     ent=tuple(x[k] for k in EQ);work=tuple(x[k] for k in WORK);assert stable.setdefault((case,'eq'),ent)==ent;assert stable.setdefault((case,p),work)==work
     assert x['digest']==mem[case,p]['digest'] and x['backing_bytes']==mem[case,p]['requested'];assert int(x['cells'])==n and int(x['phases'])==ph and int(x['ticks'])==ph*tick
     assert int(x['changes'])<=int(x['evaluated'])<=int(x['visited'])<=n*ph*tick and int(x['peak_pending'])<=n and int(x['changed_edits'])<=int(x['edits'])
     d,a,b,e=(int(x[k]) for k in WORK[4:]);assert 0<=a<=d<=ph*tick and 0<=b<=ph*tick and 0<=e<=ph
     if p in ('scan','frontier'):
      assert (d,a,b,e)==(0,0,0,0)
      if (case,p) in old:assert old[case,p]==ent+work[:4]
     if p=='scan':assert int(x['visited'])==n*ph*tick and int(x['peak_pending'])==0
     if case in ('tiny_line','sparse_line65536','sparse_clusters262144','idle_dense65536') and p in ('conservative','aggressive'):assert (d,a,b,e)==(0,0,0,0)
   assert len(orders)==12 and set(orders.values())=={1} and len(pos)==16 and set(pos.values())=={3} and len(pairs)==12 and set(pairs.values())=={6}
   out['work'][case]={p:{k:int(data[p][0][k]) for k in EQ[:-1]+WORK} for p in P}
   t=out['timing'][f'cpu{cpu}/{case}']={}
   for p in ('conservative','aggressive'):
    t[p]={}
    for base in ('scan','frontier'):
     t[p][base]={}
     for clock in ('cpu','wall'):
      for phase in ('edit','step','total'):
       ps=('edit','step') if phase=='total' else (phase,);aa=[sum(int(x[f'{k}_{clock}_ns']) for k in ps) for x in data[p]];bb=[sum(int(x[f'{k}_{clock}_ns']) for k in ps) for x in data[base]];t[p][base][f'{phase}_{clock}']=stat(aa,bb)
 (R/'summary.json').write_text(json.dumps(out,indent=2)+'\n');print('PASS 768 timing rows /192 balanced four-way groups, 32 allocator rows, exact original frozen work six workloads')
 for case in CASES:
  w=out['work'][case];print(case,'visits/dense/all/editAll',[(p,w[p]['visited'],w[p]['dense_ticks'],w[p]['input_all_ticks'],w[p]['next_all_ticks'],w[p]['edit_all_phases']) for p in P])
  for cpu in (5,8):
   x=out['timing'][f'cpu{cpu}/{case}'];print(cpu,{p:[(b,x[p][b]['total_cpu']['paired_median_change_pct'],x[p][b]['total_cpu']['wins'],x[p][b]['total_cpu']['paired_max_change_pct'],x[p][b]['total_cpu']['candidate_median_ns']/1000,x[p][b]['total_cpu']['baseline_median_ns']/1000) for b in ('scan','frontier')] for p in ('conservative','aggressive')})
if __name__=='__main__':main()
