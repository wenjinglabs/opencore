#!/usr/bin/env python3
"""Synthetic independent canonical recipe-key/fingerprint check (stdlib only)."""
import argparse,hashlib,json,struct,subprocess
from pathlib import Path
# Authored fixture names independent of Rust parser/matcher implementation.
items=sorted((
    'garden:grain','source_pack:fiber',
    'native_demo:amber_tile','native_demo:slate_chunk','native_demo:rod',
    'native_demo:panel','native_demo:frame','native_demo:bundle',
    'native_demo:mix','native_demo:tool',
))
ids={name:256+i for i,name in enumerate(items)}
slate='native_demo:slate_chunk';amber='native_demo:amber_tile';rod='native_demo:rod';grain='garden:grain'
recipes=[
    ('native_demo:make_amber_tile',0,[(slate,2)],amber,1),
    ('native_demo:panel_recipe',2,[(slate,1),None,(amber,1),None],'native_demo:panel',1),
    ('native_demo:frame_recipe',2,[None,(slate,1),None,(amber,1)],'native_demo:frame',1),
    ('native_demo:bundle_recipe',3,[(slate,64)]*9,'native_demo:bundle',2),
    ('native_demo:mix_recipe',0,[(grain,1),(rod,1)],'native_demo:mix',3),
    ('native_demo:tool_recipe',3,[None,(grain,2),None,None,(slate,1),None,None,None,None],'native_demo:tool',1),
]
def need(x,msg):
    if not x:raise ValueError(msg)
def fingerprint(pack_fingerprint):
    h=hashlib.sha256(b'OpenCore-native-recipe-registry-v1\0'+bytes.fromhex(pack_fingerprint)+struct.pack('<I',len(recipes)))
    for name,kind,tokens,out,count in sorted(recipes):
        raw_name=name.encode('ascii')
        if kind==0:tokens=sorted(tokens,key=lambda v:ids[v[0]])
        values=[0 if t is None else (ids[t[0]]<<16)|t[1]for t in tokens]
        h.update(struct.pack('<H',len(raw_name))+raw_name+bytes((kind,len(tokens)))+struct.pack('<9I',*(values+[0]*(9-len(values))))+struct.pack('<HB',ids[out],count))
    return h.hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);a=p.parse_args()
    r=subprocess.run([str(Path(a.binary).resolve()),'synthetic'],capture_output=True,text=True,timeout=10)
    need(r.returncode==0,'synthetic probe failed');s=json.loads(r.stdout)
    need(s['status']=='synthetic_recipe_registry_exact'and s['recipes']==len(recipes),'recipe count')
    need(fingerprint(s['pack_fingerprint'])==s['recipe_fingerprint'],'recipe identity differs')
    need(s['index_bytes']==2*len(recipes)and s['indexed_registry_backing']==s['scan_registry_backing']+s['index_bytes'],'index capacity')
    need(s['max_shaped_consumed']==576 and s['output_count']==2 and s['revision_delta']==1,'transaction count')
    print('Independent exact synthetic recipe fingerprint, count and index arithmetic: PASS')
if __name__=='__main__':main()
