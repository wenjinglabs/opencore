#!/usr/bin/env python3
"""No hidden filtering; paired per-run median ratios, raw frame P95."""
import csv,sys,collections,statistics,math,json
from pathlib import Path
h=Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parent/'results'
def p95(a):
    a=sorted(a);return a[max(0,math.ceil(.95*len(a))-1)]
def med(a):return statistics.median(a)
def groups(path):
    g=collections.defaultdict(list)
    for row in csv.DictReader(path.open()):
        case,budget=row['case'],row['budget']
        nums={k:int(v)for k,v in row.items()if k not in ('case','budget','order','digest')}
        nums['order']=row['order'];nums['digest']=row['digest']
        g[(case,budget)].append(nums)
        if case=='dense_shift':g[(case+('_far' if nums['frame']%2==0 else '_return'),budget)].append(nums)
    return g
def summarize(rows):
    by=collections.defaultdict(list)
    for r in rows:by[r['pair']].append(r)
    assert len(by)>=2
    cpu=[];wall=[]
    for v in by.values():
        cpu.append(sum(x['b_cpu_ns'] for x in v)/sum(x['a_cpu_ns']for x in v))
        wall.append(sum(x['b_wall_ns'] for x in v)/sum(x['a_wall_ns']for x in v))
    def d(metrics):
        a=[r['a_'+metrics]for r in rows];b=[r['b_'+metrics]for r in rows]
        return [round(med(a),2),round(med(b),2),round(p95(a),2),round(p95(b),2)]
    def counts(metric):
        a=[r['a_'+metric]for r in rows];b=[r['b_'+metric]for r in rows]
        return [sum(a),sum(b)]
    def peak(metric):
        return [max(r['a_'+metric]for r in rows),max(r['b_'+metric]for r in rows)]
    return dict(pairs=len(by),frames=len(rows),cpu_pair_pct=round((med(cpu)-1)*100,3),wall_pair_pct=round((med(wall)-1)*100,3),
        cpu_wins=sum(v<1 for v in cpu),wall_wins=sum(v<1 for v in wall),
        cpu_median_p95_ns=d('cpu_ns'),wall_median_p95_ns=d('wall_ns'),
        upload=counts('upload'),rebuild=counts('rebuild'),hits=counts('hit'),
        max_cache=peak('cache'),max_transient=peak('transient'),max_scratch=peak('scratch'),max_gpu_old_new=peak('gpu_old_new_peak'),max_scratch_peak=peak('scratch_peak'))
out={}
for path in sorted(h.glob('host*.csv')):
    rows=groups(path)
    out[path.stem]={case+'/'+budget:summarize(v) for (case,budget),v in rows.items()}
(h/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
print('affinity,budget,case,pairs,frames,paired_cpu_pct,paired_wall_pct,cpu_wins,wall_wins,CPU_median_A_ms,CPU_median_B_ms,completed_wall_median_A_ms,completed_wall_median_B_ms,completed_wall_p95_A_ms,completed_wall_p95_B_ms,upload_A_B,upload_B_B,rebuild_A,rebuild_B,peak_gpu_old_new_A,peak_gpu_old_new_B')
for aff,g in out.items():
    for case_budget,v in g.items():
        case,budget=case_budget.split('/')
        cm,wm=v['cpu_median_p95_ns'],v['wall_median_p95_ns']
        print(','.join(map(str,[aff,budget,case,v['pairs'],v['frames'],v['cpu_pair_pct'],v['wall_pair_pct'],v['cpu_wins'],v['wall_wins'],*(round(x/1e6,4)for x in [cm[0],cm[1],wm[0],wm[1],wm[2],wm[3]]),*v['upload'],*v['rebuild'],*v['max_gpu_old_new']])))
