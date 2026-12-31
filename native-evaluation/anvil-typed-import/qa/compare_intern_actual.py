#!/usr/bin/env python3
"""Independent exact private shared identity wire oracle + aggregate capacity audit."""
import argparse,collections,hashlib,json,struct,subprocess,sys
from pathlib import Path
from codec_oracle import Cursor,verify_key,exact_source,need
from oracle import MAPPING,NO_MAPPING,local_indices
from reference import expected
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent.parent/'mc-headless'))
from anvil_probe import read_region,parse_chunk,ProbeError
def parse_wire(raw):
    need(len(raw)<=64*1024*1024,'wire cap');c=Cursor(raw);need(c.take(4)==b'IWP1','wire magic')
    count,global_n,width=c.n('H'),c.n('I'),c.n('B');need(1<=count<=512 and 1<=global_n<=65536 and width==(0 if global_n==1 else 1 if global_n<=256 else 2),'header bounds')
    sections={};global_keys={};by_key={}
    for _ in range(count):
        origin=tuple(c.n('i')for _ in range(3));need(origin not in sections and all(x%16==0 for x in origin),'origin')
        n,source_n,bits=c.n('H'),c.n('H'),c.n('B');need(1<=n<=source_n<=4096 and bits==(n-1).bit_length(),'local layout')
        coverage=tuple(c.n('H')for _ in range(4));fp=c.take(32);sfp=c.take(32)
        keys=[];mapping=[]
        for _ in range(n):
            k=c.take(c.n('I'));verify_key(k);need(not keys or keys[-1]<k,'local palette order')
            raw_id,global_id=c.n('H'),c.n('H');need(raw_id==MAPPING.get(k,NO_MAPPING) and global_id<global_n,'mapping range')
            need(global_id not in global_keys or global_keys[global_id]==k,'distinct identity alias')
            need(k not in by_key or by_key[k]==global_id,'exact duplicate not interned')
            global_keys[global_id]=k;by_key[k]=global_id
            keys.append(k);mapping.append(raw_id)
        packed=c.take(c.n('I'));need(len(packed)==512*bits,'packed length')
        local=local_indices(bits,packed);need(all(i<n for i in local),'packed index')
        known_cells=sum(mapping[i]!=NO_MAPPING for i in local);known_entries=sum(v!=NO_MAPPING for v in mapping)
        need(coverage==(known_cells,4096-known_cells,known_entries,n-known_entries),'coverage')
        h=hashlib.sha256(b'OpenCore-anvil-import-palette-v1\0'+struct.pack('>H',n))
        for k in keys:h.update(struct.pack('>I',len(k)));h.update(k)
        need(h.digest()==fp,'palette fingerprint')
        h2=hashlib.sha256(b'OpenCore-anvil-import-section-v1\0'+struct.pack('>iii',*origin)+h.digest()+bytes((bits,))+struct.pack('>I',len(packed))+packed)
        need(h2.digest()==sfp,'section fingerprint')
        sections[origin]={'origin':origin,'palette':keys,'mapping':mapping,'indices':local,'packed':packed,'bits':bits,'source_n':source_n}
    need(c.pos==len(raw),'trailing wire')
    need(len(global_keys)==global_n and sorted(global_keys)==list(range(global_n)),'incomplete global pool')
    need([global_keys[i]for i in range(global_n)]==sorted(by_key),'noncanonical global ordering')
    return sections,global_n,sum(map(len,by_key)),width
def run(binary,world,aggregate=None):
    cmd=[str(binary),'wire',str(world)];p=subprocess.run(cmd,capture_output=True,timeout=60);need(p.returncode==0,'native private wire failed')
    wire,global_n,pool_bytes,width=parse_wire(p.stdout)
    root=Path(world)/'region';seen=set();counts=collections.Counter();unique=set()
    for x in range(-1,2):
        for z in range(-1,2):
            raw=read_region(root/f'r.{x//32}.{z//32}.mca',x,z);old=parse_chunk(raw,x,z);_,refs,version,_=expected(raw,x,z);need(version==4440,'source version')
            for y,ref in refs.items():
                if ref is None:continue
                origin=(x*16,y*16,z*16);need(origin in wire and origin not in seen,'section missing/duplicate');seen.add(origin)
                native=wire[origin];known,unknown,n,_=exact_source(native,ref,origin,old[y])
                need(native['source_n']==ref[0],'source palette provenance')
                counts['sections']+=1;counts['known_cells']+=known;counts['unsupported_cells']+=unknown;counts['local_entries']+=n;counts['packed_bytes']+=len(native['packed'])
                unique.update(native['palette'])
    need(seen==set(wire)and len(unique)==global_n and sum(map(len,unique))==pool_bytes,'global exact pool mismatch')
    exact=counts['known_cells']+counts['unsupported_cells']
    need(exact==4096*counts['sections'],'coverage')
    cap_exact=None
    if aggregate:
        with Path(aggregate).open('rb')as f:raw=f.read(64*1024+1)
        need(len(raw)<=64*1024,'aggregate cap');r=json.loads(raw)
        need(r['status']=='actual_shared_identity_exact'and r['sections']==counts['sections']and r['exact_cells']==exact and r['known_cells']==counts['known_cells']and r['unsupported_cells']==counts['unsupported_cells']and r['distinct_global']==global_n and r['local_entries']==counts['local_entries'],'actual aggregate coverage mismatch')
        need(r['pool_key_capacity']==pool_bytes and r['local_map_capacity']==counts['local_entries']*width and r['packed_capacity']==counts['packed_bytes']and r['chosen_payload']==r['pool_key_capacity']+r['pool_record_capacity']+r['local_map_capacity']+r['packed_capacity']and r['chosen_total']==r['chosen_payload']+r['chosen_metadata']and r['baseline_total']==r['baseline_payload']+r['baseline_metadata'],'capacity arithmetic mismatch')
        cap_exact=True
    return {'status':'actual_independent_shared_cells_exact','sections':counts['sections'],'exact_cells':exact,'known_cells':counts['known_cells'],'unsupported_cells':counts['unsupported_cells'],'source_local_entries':counts['local_entries'],'global_entries':global_n,'global_key_bytes':pool_bytes,'map_width_bytes':width,'section_palette_and_identity_fingerprints_exact':counts['sections'],'capacity_arithmetic_exact':cap_exact}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);p.add_argument('--closed-world-dir',required=True);p.add_argument('--native-aggregate');a=p.parse_args()
    try:print(json.dumps(run(Path(a.binary),a.closed_world_dir,a.native_aggregate),sort_keys=True));return 0
    except(ValueError,ProbeError,OSError,KeyError,TypeError,subprocess.SubprocessError):print(json.dumps({'status':'failed','error':'private independent shared identity oracle failed'}));return 1
if __name__=='__main__':raise SystemExit(main())
