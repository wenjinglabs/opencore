#!/usr/bin/env python3
"""Independent actual private 216-section ATIS roundtrip audit, no world writes."""
import argparse,collections,json,subprocess,sys
from pathlib import Path
from codec_oracle import parse_roundtrip,exact_source,need
from reference import expected
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent.parent/'mc-headless'))
from anvil_probe import read_region,parse_chunk,ProbeError

def run(binary,world,prior=None):
    root=Path(world)/'region';counts=collections.Counter();maxima=collections.Counter();shared=None;regions=set()
    for cz in range(-1,2):
        for cx in range(-1,2):
            rx,rz=cx//32,cz//32;path=root/f'r.{rx}.{rz}.mca';regions.add(path)
            data=read_region(path,cx,cz);old=parse_chunk(data,cx,cz);_,ref,version,_=expected(data,cx,cz)
            need(version==4440,'version')
            p=subprocess.run([str(binary),'roundtrip',str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=60)
            need(p.returncode==0,'native roundtrip failed')
            table,sections=parse_roundtrip(p.stdout);need(shared is None or shared==table,'shared builtin capacity');shared=table
            need(set(sections)==set(ref)==set(old),'section coverage')
            counts['chunks']+=1
            for y,v in ref.items():
                s=sections[y]
                if v is None:need(s is None and old[y] is None,'absence mismatch');counts['absent_sections']+=1;continue
                need(s is not None and old[y] is not None,'missing section')
                counts['sections']+=1;counts['original_retained_bytes']+=s['old_cap'];maxima['original_max_retained']=max(maxima['original_max_retained'],s['old_cap']);maxima['original_max_build_peak']=max(maxima['original_max_build_peak'],s['old_peak'])
                for name,result in zip(('lean','claims'),s['variants']):
                    known,unknown,n,keys=exact_source(result['decoded'],v,(cx*16,y*16,cz*16),old[y])
                    if name=='lean':
                        counts['known_cells']+=known;counts['unsupported_cells']+=unknown;counts['local_palettes']+=n;counts['canonical_key_bytes']+=keys
                    counts[name+'_exact_cell_roundtrips']+=known+unknown
                    counts[name+'_encoded_bytes']+=len(result['encoded']);counts[name+'_encoded_capacity']+=result['encode_capacity'];counts[name+'_decoded_retained_capacity']+=result['decode_capacity']
                    # Isolated logical single-section encode+decode profile,
                    # including original object, frame capacity and decoded
                    # section capacity. Re-encoding proof reported separately.
                    peak=s['old_cap']+result['encode_capacity']+result['decode_peak']
                    maxima[name+'_max_decode_retained']=max(maxima[name+'_max_decode_retained'],result['decode_capacity'])
                    maxima[name+'_max_encode_decode_coexistence']=max(maxima[name+'_max_encode_decode_coexistence'],peak)
                    maxima[name+'_max_with_canonical_reencode']=max(maxima[name+'_max_with_canonical_reencode'],peak+result['reencode_capacity'])
        # Keep loop counts local; never emit per-chunk info.
    need(counts['sections']*4096==counts['known_cells']+counts['unsupported_cells']==counts['lean_exact_cell_roundtrips']==counts['claims_exact_cell_roundtrips'],'incomplete parity')
    need(counts['claims_encoded_bytes']-counts['lean_encoded_bytes']==2*counts['local_palettes'],'claim overhead')
    prior_exact=None
    if prior:
        with Path(prior).open('rb')as f:b=f.read(2*1024*1024+1)
        need(len(b)<=2*1024*1024,'prior cap');r=json.loads(b)
        need(r.get('status')=='pass'and r.get('fixture')=='normal-world-section-workload','prior report')
        phase=r['runs'][-1];need(phase.get('phase')=='restart'and phase.get('exit_code')==0,'closed prior')
        s=phase['closed_workload']['summary']
        need(s['sections_with_block_payload']==counts['sections'] and s['decoded_block_cells']==counts['lean_exact_cell_roundtrips'],'prior coverage discrepancy');prior_exact=True
    return {'status':'actual_atis_roundtrip_exact','regions':len(regions),**counts,**maxima,'shared_builtin_capacity':shared,'prior_coverage_exact':prior_exact,'both_profiles_native_canonical_reencode':True,'world_written':False,'physical_device_run':False}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);p.add_argument('--closed-world-dir',required=True);p.add_argument('--normal-workload-report');a=p.parse_args()
    try:print(json.dumps(run(Path(a.binary),a.closed_world_dir,a.normal_workload_report),sort_keys=True));return 0
    except(ValueError,ProbeError,OSError,KeyError,TypeError,subprocess.SubprocessError):print(json.dumps({'status':'failed','error':'private codec oracle mismatch'}));return 1
if __name__=='__main__':raise SystemExit(main())
