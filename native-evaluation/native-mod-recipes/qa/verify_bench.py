#!/usr/bin/env python3
"""Recompute exact synthetic benchmark summaries from raw AB/BA samples."""
import argparse,json,statistics,re
from pathlib import Path
def need(x,msg):
    if not x:raise ValueError(msg)
def check(path):
    raw=Path(path).read_bytes();need(len(raw)<=256*1024,'raw cap')
    rows=[json.loads(v)for v in raw.splitlines()]
    need([x['recipes']for x in rows]==[1,8,32,128,512,1024],'recipe sizes')
    for r in rows:
        n=r['recipes'];ops=r['operations'];p=r['samples']
        need(ops==32768 and r['pairs']==len(p)==16 and r['authored_cases']==2*n,'sample shape')
        need(r['hit_queries']+r['miss_queries']==ops and r['hit_queries']>0 and r['miss_queries']>0,'request mix')
        need(r['exact_oracle'] is True and r['index_bytes']==2*n and r['indexed_registry_backing']==r['scan_registry_backing']+r['index_bytes'],'memory/oracle')
        digest=p[0]['scan_digest'];need(re.fullmatch('[0-9a-f]{16}',digest)is not None,'digest')
        for i,x in enumerate(p):
            need(x['order']==('AB'if i%2==0 else 'BA'),'alternation')
            need(all(type(x[k])is int and x[k]>0 for k in ('scan_cpu_ns','indexed_cpu_ns','scan_wall_ns','indexed_wall_ns')),'time range')
            need(x['scan_digest']==x['indexed_digest']==digest,'timed oracle')
        med=lambda key:statistics.median(x[key]/ops for x in p)
        fields={'scan_cpu_ns_per_op':med('scan_cpu_ns'),'indexed_cpu_ns_per_op':med('indexed_cpu_ns'),'scan_wall_ns_per_op':med('scan_wall_ns'),'indexed_wall_ns_per_op':med('indexed_wall_ns'),
          'median_paired_cpu_delta_percent':statistics.median(100*(x['indexed_cpu_ns']/x['scan_cpu_ns']-1)for x in p)}
        need(all(abs(r[k]-v)<=0.00051 for k,v in fields.items()),'median recompute')
        need(r['indexed_wins']==sum(x['indexed_cpu_ns']<x['scan_cpu_ns']for x in p),'wins recompute')
    return len(rows)*16
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('files',nargs='+');a=p.parse_args()
    n=sum(check(f)for f in a.files);print(f'Independent exact raw benchmark recomputation: {n} AB/BA pairs PASS')
if __name__=='__main__':main()
