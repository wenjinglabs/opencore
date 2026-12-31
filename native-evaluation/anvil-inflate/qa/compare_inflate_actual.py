#!/usr/bin/env python3
"""Actual private 9 selected Anvil records: Rust bounded output vs independent
Python zlib with complete/trailing checks. Only aggregate lengths and SHA
match counts/private combined digest; no NBT interpretation/raw output.
"""
import argparse,collections,hashlib,json,subprocess,sys,zlib
from pathlib import Path
HERE=Path(__file__).resolve().parent;sys.path.insert(0,str(HERE.parent.parent/'anvil-container'/'qa'))
from compare_actual import read_bounded,reference_parse,reference_chunk
MAX_INPUT=255*4096-5;MAX_OUTPUT=8*1024*1024;GRID=tuple((x,z)for z in range(-1,2)for x in range(-1,2))

def need(ok,why):
    if not ok:raise ValueError(why)

def decode_python(codec,payload,limit=MAX_OUTPUT):
    need(type(limit)is int and 0<=limit<=MAX_OUTPUT and 0<len(payload)<=MAX_INPUT,'invalid Python input/cap')
    if codec==3:
        need(len(payload)<=limit,'plain output exceeds cap');return bytes(payload)
    need(codec in(1,2),'unsupported codec');d=zlib.decompressobj(31 if codec==1 else 15);v=d.decompress(payload,limit+1)
    need(len(v)<=limit,'Python output cap exceeded');need(d.eof and not d.unconsumed_tail and not d.unused_data,'incomplete/trailing/multiple Python stream')
    return v

def probe(binary,mode,path,rx,rz,cx,cz,limit=MAX_OUTPUT):
    p=subprocess.run([str(binary),mode,str(path),str(rx),str(rz),str(cx),str(cz),str(limit)],capture_output=True,timeout=60)
    need(p.returncode==0,'Rust bounded decode rejected selected actual record');return p.stdout

def prior_storage(report,records):
    with Path(report).open('rb')as f:b=f.read(2*1024*1024+1)
    need(len(b)<=2*1024*1024,'prior report exceeds cap');r=json.loads(b);need(r.get('status')=='pass'and r.get('fixture')=='normal-world-section-workload'and r.get('scope')=='dedicated_server_no_players_no_rendering','bad prior actual workload');phase=r['runs'][-1];need(phase.get('phase')=='restart'and phase.get('exit_code')==0,'prior final not closed');w=phase['closed_workload'];need(w['forced_ticket_proof']=={'forced_ticket_count':9,'forced_grid_exact':True},'bad prior forced grid proof')
    exp=collections.Counter((x['compression'],x['stored_chunk_payload_bytes'],x['uncompressed_chunk_nbt_bytes'],x['allocated_region_bytes'])for x in w['anonymized_chunk_storage_records']);need(exp==collections.Counter(records),'decoded lengths/codec differ from prior independently measured storage aggregate');return True

def run(binary,world,previous):
    root=Path(world)/'region';files={};records=[];hashes=[];codecs=collections.Counter()
    for cx,cz in GRID:
        rx,rz=cx//32,cz//32;k=(rx,rz)
        if k not in files:
            path=root/f'r.{rx}.{rz}.mca';data=read_bounded(path);files[k]=(path,data,reference_parse(data))
        path,data,index=files[k];codec,a,b,alloc,length=reference_chunk(index,rx,rz,cx,cz);payload=memoryview(data)[a:b];expected=decode_python(codec,payload);meta=json.loads(probe(binary,'metadata',path,rx,rz,cx,cz));need(type(meta)is dict and type(meta.get('borrowed'))is bool and all(type(v)is int for k,v in meta.items()if k!='borrowed')and meta=={'codec':codec,'payload_bytes':len(payload),'decoded_bytes':len(expected),'allocated_bytes':alloc,'borrowed':codec==3},'decoded metadata differs');raw=probe(binary,'decoded',path,rx,rz,cx,cz);need(len(raw)==len(expected),'decoded length differs');h=hashlib.sha256(expected).digest();need(hashlib.sha256(raw).digest()==h,'decoded SHA differs');hashes.append(h);records.append((codec,len(payload),len(expected),alloc));codecs[codec]+=1
    need(len(records)==9,'incomplete selected record proof');prior=prior_storage(previous,records)if previous else None
    return {'status':'actual_bounded_inflate_exact','selected_chunks':len(records),'regions':len(files),'exact_decoded_length_matches':len(records),'exact_decoded_sha256_matches':len(hashes),'codec_histogram':{str(k):v for k,v in sorted(codecs.items())},'compressed_input_bytes_total':sum(x[1]for x in records),'decoded_bytes_total':sum(x[2]for x in records),'max_decoded_chunk_bytes':max(x[2]for x in records),'combined_decoded_digest_sha256':hashlib.sha256(b''.join(hashes)).hexdigest(),'prior_storage_aggregate_exact':prior,'python_zlib_runtime':zlib.ZLIB_RUNTIME_VERSION,'output_cap_bytes':MAX_OUTPUT,'nbt_interpreted':False}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);p.add_argument('--closed-world-dir',required=True);p.add_argument('--normal-workload-report');a=p.parse_args()
    try:print(json.dumps(run(Path(a.binary),a.closed_world_dir,a.normal_workload_report),sort_keys=True));return 0
    except(ValueError,OSError,KeyError,TypeError,subprocess.SubprocessError,zlib.error)as e:print(json.dumps({'status':'failed','error':str(e)[:160]}));return 1
if __name__=='__main__':raise SystemExit(main())
