#!/usr/bin/env python3
"""Verify the complete paired window output and summarize CPU and wall."""
import csv,collections,statistics as st,math,json,sys,re
cases=('idle','flat_walk','wall_jump','terrain_mixed','touch_edit','touch_miss')
groups=collections.defaultdict(list)
with open(sys.argv[1],newline='') as f:
    for r in csv.DictReader(f):
        c=r['case'];p=int(r['pair']);v=r['variant']
        assert c in cases and v in ('A','B') and p>=0
        assert r['order']==('AB' if p%2==0 else 'BA')
        idx=int(r['window']);n=int(r['steps']);cpu=int(r['cpu_ns']);wall=int(r['wall_ns'])
        assert n==100 and min(cpu,wall)>0 and idx==len(groups[c,p,v])
        assert re.fullmatch(r'(?:[0-9a-f]{8}:){5}[0-9a-f]{8}',r['pose_bits'])
        groups[c,p,v].append((cpu,wall,int(r['revision']),r['pose_bits']))
def q(v,n):return sorted(v)[math.ceil(len(v)*n)-1]
def pct(a,b):return round(100*(b/a-1),2)
result={}
for c in cases:
    pairs=sorted(p for a,p,b in groups if a==c and b=='A')
    assert pairs==list(range(len(pairs))) and len(pairs)%2==0
    ac=[];bc=[];aw=[];bw=[];change=[];outcomes=set()
    for i in pairs:
        a,b=groups[c,i,'A'],groups[c,i,'B']
        assert len(a)==len(b)==1000
        assert all(x[2:]==y[2:] for x,y in zip(a,b))
        outcomes.update(x[2:] for x in a)
        av=[x[0] for x in a];bv=[x[0] for x in b]
        ac.extend(av);bc.extend(bv);aw.extend(x[1] for x in a);bw.extend(x[1] for x in b)
        change.append(pct(sum(av),sum(bv)))
    assert len(outcomes)==1
    rev,pose=outcomes.pop()
    result[c]=dict(pairs=len(pairs),steps_per_pair_per_arm=100000,windows_per_arm=len(ac),window_steps=100,
        paired_cpu_sum_median_pct=round(st.median(change),2),faster_pairs=sum(x<0 for x in change),
        median_cpu_ns_per_step_over_window=[round(st.median(ac)/100,2),round(st.median(bc)/100,2)],
        p95_cpu_ns_per_step_over_window=[round(q(ac,.95)/100,2),round(q(bc,.95)/100,2)],
        p95_cpu_window_pct=pct(q(ac,.95),q(bc,.95)),
        p95_wall_window_pct=pct(q(aw,.95),q(bw,.95)),
        final_revision=rev,final_pose_bits=pose)
assert len(groups)==sum(x['pairs']*2 for x in result.values())
print(json.dumps(result,indent=2))
