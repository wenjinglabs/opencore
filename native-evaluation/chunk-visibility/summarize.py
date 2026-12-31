#!/usr/bin/env python3
"""Validate complete bounded CPU/GL pair results and count parity gates."""
import csv,collections,json,statistics as st,sys
def decision(path):
    by=collections.defaultdict(list)
    for r in csv.DictReader(open(path,newline='')):
        r={k:(v if k=='order' else int(v)) for k,v in r.items()}
        assert r['chunks'] in (4,64,256,1024)
        assert r['frames']==(16384 if r['chunks']==4 else 1024)
        assert r['order']==('AB' if r['pair']%2==0 else 'BA')
        assert min(r['a_cpu_ns'],r['b_cpu_ns'],r['a_wall_ns'],r['b_wall_ns'])>0
        assert r['b_draws']<=r['a_draws'] and r['b_vertices']<=r['a_vertices']
        assert r['a_draws']==r['chunks']*r['frames']
        by[r['chunks']].append(r)
    assert sorted(by)==[4,64,256,1024]
    result={}
    for n,rows in by.items():
        assert [r['pair'] for r in rows]==list(range(24))
        a_draw,b_draw,a_vert,b_vert,frames=first=tuple(rows[0][key] for key in ('a_draws','b_draws','a_vertices','b_vertices','frames'))
        assert all(first==tuple(r[k] for k in ('a_draws','b_draws','a_vertices','b_vertices','frames')) for r in rows)
        result[str(n)]=dict(pairs=24,frames_per_arm=24*frames,boxes_tested_per_arm=24*frames*n,
          count_loop_median_cpu_ns_per_frame=[round(st.median(r[key]/frames for r in rows),2) for key in ('a_cpu_ns','b_cpu_ns')],
          paired_extra_cpu_ns_per_frame=round(st.median((r['b_cpu_ns']-r['a_cpu_ns'])/frames for r in rows),2),
          per_128_route_draws=[a_draw*128//frames,b_draw*128//frames],
          per_128_route_vertices=[a_vert*128//frames,b_vert*128//frames],
          draw_reduction_pct=round(100*(1-b_draw/a_draw),2),
          vertex_reduction_pct=round(100*(1-b_vert/a_vert),2))
    return result
def render(path,pilot,mode=False):
    by=collections.defaultdict(list);pixels=[]
    for x in csv.reader(open(path)):
        if x[0]=='pixel':
            assert len(x)==11 and [int(e) for e in x[2:5]]==[0,0,0] and int(x[5])==19200
            assert int(x[7])<=int(x[6]) and int(x[9])<=int(x[8]);pixels.append(x)
        if x[0]==('render_mode' if mode else 'render'):
            assert len(x)==13
            tag=x[1];pair=int(x[2]);order=x[3];n,a,b,aw,bw,ad,bd,av,bv=[int(e) for e in x[4:]]
            assert tag in ('all_visible','camera_route') and order==('AB' if pair%2==0 else 'BA')
            assert n==(16 if tag=='all_visible' else (32 if pilot else 128)) and min(a,b,aw,bw)>0
            assert bd<=ad and bv<=av
            by[tag].append((pair,n,a,b,aw,bw,ad,bd,av,bv))
    assert len(pixels)==153 and len([p for p in pixels if p[1].startswith('route_')])==128
    result={}
    for tag,rows in by.items():
        assert [r[0] for r in rows]==list(range(24 if mode else 16)) and len({r[-4:] for r in rows})==1
        n=rows[0][1];ad,bd,av,bv=rows[0][-4:]
        result[tag]=dict(pairs=len(rows),frames_per_pair=n,
            paired_submit_cpu_median_pct=round(st.median(100*(b/a-1) for _,n,a,b,aw,bw,ad,bd,av,bv in rows),2),
            paired_finish_wall_median_pct=round(st.median(100*(bw/aw-1) for _,n,a,b,aw,bw,ad,bd,av,bv in rows),2),
            candidate_faster_wall_pairs=sum(bw<aw for _,n,a,b,aw,bw,ad,bd,av,bv in rows),
            median_wall_ms_per_frame=[round(st.median(r[k]/n/1e6 for r in rows),5) for k in (4,5)],
            submitted_draws=[ad,bd],submitted_vertices=[av,bv])
    assert len(result)==2
    return dict(pixel_frames=len(pixels),pixel_count=153*19200,results=result)
if __name__=='__main__':
    mode,path=sys.argv[1:3]
    print(json.dumps(decision(path) if mode=='decision' else render(path,mode=='render-pilot',mode=='render-mode'),indent=2))
