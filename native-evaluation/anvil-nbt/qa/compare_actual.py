#!/usr/bin/env python3
"""Independent local selected-chunk exact metadata/palette/long-data check.
Raw frames/coordinates/strings stay in process memory; only aggregate counts.
No client, assets, server launch, file writes or raw world export.
"""
import argparse,collections,hashlib,json,subprocess,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent.parent/'mc-headless'))
from anvil_probe import read_region,parse_chunk,ProbeError
from reference import expected,parse_wire,need
GRID=tuple((x,z)for z in range(-1,2)for x in range(-1,2))
def probe(binary,mode,path,rx,rz,cx,cz):
    p=subprocess.run([str(binary),mode,str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=60)
    need(p.returncode==0,'Rust NBT failed closed');return p.stdout

def run(binary,world,prior=None):
    root=Path(world)/'region';n=collections.Counter();hist=collections.Counter();versions=collections.Counter();region_files=set()
    for cx,cz in GRID:
        rx,rz=cx//32,cz//32;path=root/f'r.{rx}.{rz}.mca';region_files.add(path)
        raw=read_region(path,cx,cz);original=parse_chunk(raw,cx,cz);ref,sections,version,nodes=expected(raw,cx,cz)
        need(version==4440,'official pinned version mismatch')
        wire=probe(binary,'metadata',path,rx,rz,cx,cz);actual_x,actual_z,actual_v,actual=parse_wire(wire)
        need((actual_x,actual_z,actual_v)==(cx,cz,version),'coordinate/version mismatch')
        need(int(probe(binary,'framing',path,rx,rz,cx,cz))==nodes,'node count mismatch')
        need(set(actual)==set(sections)==set(original),'section Y mismatch')
        need(wire==ref,'canonical metadata stream mismatch')
        n['chunks']+=1;n['decoded_nbt_bytes']+=len(raw);n['section_records']+=len(sections);n['framing_nodes']+=nodes;versions[version]+=1
        for y,part in sections.items():
            found=actual[y];old=original[y]
            if part is None:
                need(found is old is None,'absent state mismatch');n['no_block_payload']+=1;continue
            count,frame,words=part;got_count,got_frame,got_words=found
            need(old is not None and len(old.entries)==count==got_count,'palette count mismatch')
            need(hashlib.sha256(frame).digest()==hashlib.sha256(got_frame).digest(),'palette fingerprint mismatch')
            need((words is None)==(got_words is None),'long-data presence mismatch')
            if words is not None:
                need(len(words)==len(got_words) and hashlib.sha256(words).digest()==hashlib.sha256(got_words).digest(),'long-data fingerprint mismatch')
                need(len(words)==(len(old.words)*8 if old.words is not None else 0),'legacy array bytes mismatch')
                n['word_present_sections']+=1;n['long_data_bytes']+=len(words);n['long_data_sha_matches']+=1
            else:n['word_absent_sections']+=1
            n['block_sections']+=1;n['palette_entries']+=count;n['palette_sha_matches']+=1;n['cells_index_validated']+=4096;hist[count]+=1
    prior_exact=None
    if prior:
        with Path(prior).open('rb')as f:p=f.read(2*1024*1024+1)
        need(len(p)<=2*1024*1024,'prior huge');r=json.loads(p)
        need(r.get('status')=='pass'and r.get('fixture')=='normal-world-section-workload','prior workload invalid')
        final=r['runs'][-1];need(final.get('phase')=='restart'and final.get('exit_code')==0,'not closed restart')
        s=final['closed_workload']['summary']
        fields={'decoded_chunks':'chunks','present_section_records':'section_records','sections_with_block_payload':'block_sections','section_records_without_block_payload':'no_block_payload','decoded_block_cells':'cells_index_validated','packed_state_long_bytes_total':'long_data_bytes','chunk_uncompressed_nbt_bytes_total':'decoded_nbt_bytes'}
        need(all(s[k]==n[v]for k,v in fields.items())and s['stored_palette_entries_histogram']=={str(k):v for k,v in hist.items()},'prior storage/palette aggregate mismatch');prior_exact=True
    return {'status':'actual_nbt_metadata_exact','regions':len(region_files),**dict(n),'coordinate_and_version_matches':n['chunks'],'section_y_and_presence_matches':n['section_records'],'palette_histogram':{str(k):v for k,v in sorted(hist.items())},'data_version_histogram':dict(versions),'prior_aggregate_exact':prior_exact,'registry_conversion':False,'light_interpreted':False}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);p.add_argument('--closed-world-dir',required=True);p.add_argument('--normal-workload-report')
    a=p.parse_args()
    try:print(json.dumps(run(Path(a.binary),a.closed_world_dir,a.normal_workload_report),sort_keys=True));return 0
    except (ValueError,ProbeError,OSError,KeyError,TypeError,subprocess.SubprocessError):print(json.dumps({'status':'failed','error':'independent private comparison failed'}));return 1
if __name__=='__main__':raise SystemExit(main())
