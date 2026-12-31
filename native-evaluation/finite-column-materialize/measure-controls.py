#!/usr/bin/env python3
import csv,subprocess,sys,pathlib,statistics,math
bins=dict(zip('AC',sys.argv[1:3]));dst=pathlib.Path(sys.argv[3]);cpus=list(map(int,sys.argv[4].split(',')));G=8;N=3
def q(a,p):return sorted(a)[math.ceil(len(a)*p)-1]
rows=[];summ=[]
for cpu in cpus:
 for mode in ('scalar','base','ro-open','ro-shift'):
  t=('cpu_ns','wall_ns');pairs={k:[]for k in t};op={a:{k:[]for k in t}for a in 'AC'}
  for g in range(G):
   order='AC'if g%2==0 else'CA';got={}
   for arm in order:
    x=list(csv.DictReader(subprocess.check_output(['taskset','-c',str(cpu),bins[arm],mode,str(N)],text=True).splitlines()));assert len(x)==N
    got[arm]=x
    for i,r in enumerate(x):
     assert r['mode']==mode and int(r['sample'])==i
     rows.append(dict(cpu=cpu,group=g,order=order,arm=arm,**r))
     for k in t:op[arm][k].append(int(r[k]))
   assert [x['digest']for x in got['A']]==[x['digest']for x in got['C']]
   for k in t:pairs[k].append(statistics.median([int(v[k])for v in got['C']])/statistics.median([int(v[k])for v in got['A']]))
  for k,p in pairs.items():
   a,c=[op[x][k]for x in'AC'];summ.append(dict(cpu=cpu,mode=mode,clock=k,A_median_ns=statistics.median(a),C_median_ns=statistics.median(c),A_P95_ns=q(a,.95),C_P95_ns=q(c,.95),paired_median=statistics.median(p),paired_P90=q(p,.9),wins=sum(x<1 for x in p)))
  print(cpu,mode,'cpu',summ[-2]['paired_median'],summ[-2]['paired_P90'],'wall',summ[-1]['paired_median'],summ[-1]['paired_P90'],flush=True)
  for path,v in ((dst,rows),(dst.with_name(dst.stem+'-summary.csv'),summ)):
   tmp=path.with_suffix('.tmp')
   with tmp.open('w',newline='')as f:w=csv.DictWriter(f,fieldnames=v[0].keys());w.writeheader();w.writerows(v)
   tmp.replace(path)
