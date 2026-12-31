#!/usr/bin/env python3
"""Validate bounded Mesa render probe output, summarize paired timing ratios."""
import csv,collections,json,statistics as st,sys
rows=list(csv.reader(open(sys.argv[1],newline='')))
sets=collections.defaultdict(list);pixels=[]
for row in rows:
    if row[0]=="pixel":
        assert len(row)==6 and [int(x) for x in row[2:5]]==[0,0,0] and int(row[5])==19200
        pixels.append(row[1])
    elif row[0]=="render":
        assert len(row)==12
        scene,mode=row[1:3];pair=int(row[3]);order=row[4]
        n,a,b,aw,bw,ab,bb=(int(x) for x in row[5:])
        assert scene in ('terrain','checkerboard') and mode in ('stable','upload')
        assert order==('AB' if pair%2==0 else 'BA') and min(n,a,b,aw,bw)>0
        assert n==(8 if scene=='terrain' else 3)
        assert ab==3*bb and ((ab==0)==(mode=='stable'))
        sets[scene,mode].append((pair,n,a,b,aw,bw,ab,bb))
assert pixels==['terrain_first_person','terrain_overhead','terrain_turn','interior_edit','seam_edit',
    'explicit_depth_occlusion','explicit_depth_occlusion','noisy','checkerboard','empty_clear']
assert rows[-1]==['PASS_COLOR_DEPTH_QUAD_ORACLE']
assert len(sets)==4
result={}
for (scene,mode),v in sets.items():
    assert [r[0] for r in v]==list(range(12))
    assert len({(r[1],r[6],r[7]) for r in v})==1
    result[f'{scene}_{mode}']=dict(pairs=12,frames_per_pair=v[0][1],
        submit_thread_cpu_paired_median_pct=round(st.median([100*(b/a-1) for _,n,a,b,aw,bw,ab,bb in v]),2),
        wall_paired_median_pct=round(st.median([100*(bw/aw-1) for _,n,a,b,aw,bw,ab,bb in v]),2),
        candidate_faster_wall_pairs=sum(bw<aw for _,n,a,b,aw,bw,ab,bb in v),
        wall_median_ms_per_frame=[round(st.median([aw/n/1e6 for _,n,a,b,aw,bw,ab,bb in v]),4),
          round(st.median([bw/n/1e6 for _,n,a,b,aw,bw,ab,bb in v]),4)],
        upload_bytes_per_frame=[v[0][6],v[0][7]])
print(json.dumps(dict(pixel_frames=len(pixels),pixel_count=len(pixels)*19200,results=result),indent=2))
