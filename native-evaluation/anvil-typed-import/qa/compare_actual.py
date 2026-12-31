#!/usr/bin/env python3
"""Exact previously authorized private closed 9-chunk import QA.
Never output raw block names, property values, coordinates, words or digests.
"""
import argparse,collections,json,subprocess,sys
from pathlib import Path
from oracle import parse_wire,validate_section,expected,need
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent.parent/'mc-headless'))
from anvil_probe import read_region,parse_chunk,ProbeError

def run(binary,world,prior=None):
    root=Path(world)/'region';counts=collections.Counter();widths=collections.Counter();palettes=collections.Counter();regions=set();max_retained=max_peak=0;shared_size=None
    for cz in range(-1,2):
        for cx in range(-1,2):
            rx,rz=cx//32,cz//32;path=root/f'r.{rx}.{rz}.mca';regions.add(path)
            nbt=read_region(path,cx,cz);old=parse_chunk(nbt,cx,cz);_,reference,version,_=expected(nbt,cx,cz)
            need(version==4440,'version mismatch')
            p=subprocess.run([str(binary),str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=60)
            need(p.returncode==0,'typed importer rejected actual record')
            shared,actual=parse_wire(p.stdout);need(shared_size is None or shared_size==shared,'table capacity mismatch');shared_size=shared
            need(set(actual)==set(reference)==set(old),'section record mismatch')
            counts['chunks']+=1
            for y,ref in reference.items():
                s=actual[y]
                if ref is None:
                    need(s is None and old[y] is None,'absence mismatch');counts['absent_block_payload_sections']+=1;continue
                need(s is not None and old[y] is not None,'missing payload')
                a=validate_section(s,ref,(16*cx,16*y,16*cz),old[y]);counts['block_sections']+=1
                widths[a['bits']]+=1;palettes[a['local_entries']]+=1
                for k,v in a.items():
                    if k not in ('bits','peak','scratch_capacity'):counts[k]+=v
                max_retained=max(max_retained,a['retained']);max_peak=max(max_peak,a['peak'])
                if a['known_cells']==4096:counts['all_builtin_sections']+=1
                elif a['known_cells']==0:counts['all_unsupported_sections']+=1
                else:counts['mixed_support_sections']+=1
    need(counts['known_cells']+counts['unsupported_cells']==counts['block_sections']*4096,'cell total mismatch')
    prior_exact=None
    if prior:
        with Path(prior).open('rb')as f:b=f.read(2*1024*1024+1)
        need(len(b)<=2*1024*1024,'prior huge');r=json.loads(b)
        need(r.get('status')=='pass'and r.get('fixture')=='normal-world-section-workload','bad prior')
        phase=r['runs'][-1];need(phase.get('phase')=='restart'and phase.get('exit_code')==0,'not closed prior')
        t=phase['closed_workload']['summary']
        source_count=sum(int(k)*v for k,v in t['stored_palette_entries_histogram'].items())
        need((counts['block_sections'],counts['source_entries'],counts['known_cells']+counts['unsupported_cells'])==(t['sections_with_block_payload'],source_count,t['decoded_block_cells']),'prior aggregate mismatch');prior_exact=True
    return {'status':'actual_imported_canonical_cells_exact','regions':len(regions),**dict(counts),'exact_cell_identity_matches':counts['known_cells']+counts['unsupported_cells'],'palette_fingerprint_matches':counts['block_sections'],'section_fingerprint_matches':counts['block_sections'],'local_palette_histogram':{str(k):v for k,v in sorted(palettes.items())},'local_index_width_histogram':{str(k):v for k,v in sorted(widths.items())},'shared_builtin_backing_capacity':shared_size,'max_section_retained_capacity':max_retained,'max_section_logical_build_peak_capacity':max_peak,'prior_aggregate_exact':prior_exact,'gameplay_imported':False,'physical_device_run':False}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);p.add_argument('--closed-world-dir',required=True);p.add_argument('--normal-workload-report');a=p.parse_args()
    try:print(json.dumps(run(Path(a.binary),a.closed_world_dir,a.normal_workload_report),sort_keys=True));return 0
    except(ValueError,ProbeError,OSError,KeyError,TypeError,subprocess.SubprocessError):print(json.dumps({'status':'failed','error':'private independent typed import comparison failed'}));return 1
if __name__=='__main__':raise SystemExit(main())
