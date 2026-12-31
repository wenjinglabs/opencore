#!/usr/bin/env python3
"""Post-close normal-world dominant typed-state count histogram only.
Use the same pinned closed metadata/region parser. No IDs, positions, cell
patterns or anonymized per-section records leave this CLI.
"""
import argparse,collections,json,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent))
from normal_world_workload import GRID,YS,world_metadata,forced_tickets,parse_measured_chunk,read_region
from anvil_probe import ProbeError,require
BUCKETS=('0-1023','1024-2047','2048-3071','3072-3583','3584-4095','4096')

def dominant_count(blocks):
    by_index=collections.Counter(blocks.index_at(i)for i in range(4096));typed=collections.Counter()
    for j,n in by_index.items():
        v=blocks.entries[j];typed[(v['id'],tuple(sorted(v['properties'].items())))]+=n
    require(sum(typed.values())==4096 and bool(typed),'bad_dominant_count');return max(typed.values())

def bucket(v):
    require(type(v)is int and 1<=v<=4096,'bad_dominant_count_range')
    return '0-1023'if v<1024 else '1024-2047'if v<2048 else '2048-3071'if v<3072 else '3072-3583'if v<3584 else '3584-4095'if v<4096 else '4096'

def aggregate(world):
    world=Path(world);world_metadata(world/'level.dat');forced_tickets(world/'data'/'chunks.dat');counts=collections.Counter();buckets=collections.Counter()
    for cx,cz in GRID:
        raw=read_region(world/'region'/f'r.{cx//32}.{cz//32}.mca',cx,cz);parts,_=parse_measured_chunk(raw,cx,cz)
        for sy,part in parts.items():
            b=part['blocks']
            if b is not None:require(sy in YS,'out_of_range_dominant_section');v=dominant_count(b);counts[v]+=1;buckets[bucket(v)]+=1
    return {'status':'closed_world_dominant_aggregate','sections':sum(counts.values()),'dominant_typed_count_histogram':{str(k):n for k,n in sorted(counts.items())},'dominant_typed_count_buckets':{k:buckets[k]for k in BUCKETS}}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--closed-world-dir',required=True);a=p.parse_args()
    try:print(json.dumps(aggregate(a.closed_world_dir),sort_keys=True));return 0
    except(ProbeError,OSError,ValueError,UnicodeError)as e:print(json.dumps({'status':'failed','error':str(e)[:160]}));return 1
if __name__=='__main__':raise SystemExit(main())
