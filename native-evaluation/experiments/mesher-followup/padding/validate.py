#!/usr/bin/env python3
"""Strict schema/provenance and complete-digest check; paired isolated CPU metrics only."""
import argparse,json,pathlib,statistics as s
p=argparse.ArgumentParser(__doc__);p.add_argument('report',type=pathlib.Path);p.add_argument('--host',action='store_true');a=p.parse_args()
assert a.report.stat().st_size<=65536,'oversize report'
def no_duplicate(pairs):
    out={}
    for k,v in pairs:
        assert k not in out,'duplicate JSON key'
        out[k]=v
    return out
r=json.loads(a.report.read_text(),object_pairs_hook=no_duplicate)
expected={
 'schema_version':1,'status':'ok','kind':'standalone_padding_cpu',
 'target_arch':'x86_64' if a.host else 'aarch64',
 'target_os':'linux' if a.host else 'android',
 'upstream':'97dd36553a67cbd7af3038603464f7725b9efaa0',
 'a_blob':'9c87aecdaed8b44b4f7e5f913294019a64f7a120',
 'b_blob':'caeadad09079723b769e2595a7cfe124b92679ec',
 'clock':'thread_cpu_ns','oracle_cases':7680,'oracle_cells_per_variant':61440000}
for k,v in expected.items():assert type(r[k]) is type(v) and r[k]==v,k
assert r['profile'] in ('quick','full')
n,reps=(6,192) if r['profile']=='quick' else (12,1024)
def pos(v):assert type(v) is int and v>0
pos(r['elapsed_wall_ms'])
digests=dict(zip([f'f{f}_{scene}' for f in (4,0,3) for scene in ('all_loaded','mixed_75pct_full','isolated','one_west_missing')],(
 'd03f3cb1833d06a5','4ba3f60c7ba747b5','4b59845c19d3f125','04a126474a2e26a5',
 'd535bb2d450a7725','4346702f448ac0e5','dba59829d4cd0325','653ab4fcd0e61725',
 '7e11e2185e9dfd25','d9cbaf0d7ac76499','468529f4e4a11025','3b429fb849a02d25')))
assert type(r['results']) is list and len(r['results'])==len(digests)
print('id,pairs,median_a_us,median_b_us,median_paired_cpu_delta_pct,b_faster')
for item in r['results']:
    id=item['id'];assert item['oracle_ok'] is True and item['output_digest_hex']==digests.pop(id)
    assert type(item['section_fills']) is int and item['section_fills']==reps
    assert type(item['padded_cells']) is int and item['padded_cells']==8000
    assert type(item['samples']) is list and len(item['samples'])==n
    pairs=[]
    for i,v in enumerate(item['samples']):
        assert v['order']==['AB','BA'][i%2]
        pos(v['a_ns']);pos(v['b_ns'])
        pairs.append((v['a_ns']/reps/1000,v['b_ns']/reps/1000))
    x,y=zip(*pairs)
    print(f'{id},{n},{s.median(x):.3f},{s.median(y):.3f},{100*s.median(b/a-1 for a,b in pairs):+.2f},{sum(b<a for a,b in pairs)}')
assert not digests
