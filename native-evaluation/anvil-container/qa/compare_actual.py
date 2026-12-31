#!/usr/bin/env python3
"""Independent strict container-only Python oracle; private actual 9 chunks.
Rust payload bytes travel only through local subprocess pipe to hashlib;
no payload bytes or per-chunk coordinates/digests in aggregate output.
No decompression. Optional resident-byte framing microbenchmark, not import.
"""
import argparse,collections,hashlib,json,os,stat,statistics,struct,subprocess,time
from pathlib import Path
MAX=512*1024*1024;SECTOR=4096;HEADER=8192;GRID=tuple((x,z)for z in range(-1,2)for x in range(-1,2));REPS=300;SAMPLES=7

def need(ok,why):
    if not ok:raise ValueError(why)

def read_bounded(path):
    path=Path(path);info=path.lstat();need(stat.S_ISREG(info.st_mode)and HEADER<=info.st_size<=MAX,'private file not bounded regular region')
    # Linux final-component no-follow/nonblocking; bounded closed-file QA,
    # not a snapshot guarantee if a writer concurrently changes the world.
    fd=os.open(path,os.O_RDONLY|os.O_NONBLOCK|os.O_NOFOLLOW)
    with os.fdopen(fd,'rb')as f:
        opened=os.fstat(f.fileno());need(stat.S_ISREG(opened.st_mode)and (opened.st_dev,opened.st_ino,opened.st_size)==(info.st_dev,info.st_ino,info.st_size),'private file changed before read');data=f.read(MAX+1);after=os.fstat(f.fileno())
        need(len(data)==info.st_size and (opened.st_size,opened.st_mtime_ns,opened.st_ctime_ns)==(after.st_size,after.st_mtime_ns,after.st_ctime_ns),'private file changed during read')
    return data

def reference_parse(data):
    """Independent Python container validation aligned with Rust strict whole
    region rule. Original Python read_region only validates selected record
    and decompresses, so never benchmark that against this framing-only path.
    Return index of (codec, body_start, body_end, allocated, record_length).
    """
    n=len(data);need(HEADER<=n<=MAX and n%SECTOR==0,'invalid aligned region size');sectors=n//SECTOR;ext=[]
    for slot,(word,)in enumerate(struct.iter_unpack('>I',memoryview(data)[:SECTOR])):
        if not word:continue
        a=word>>8;c=word&255;need(a>=2 and c>0 and a+c<=sectors,'invalid location extent');ext.append((a,a+c,slot))
    ext.sort()
    for a,b in zip(ext,ext[1:]):need(a[1]<=b[0],'overlap or duplicate extent')
    out={}
    for a,b,slot in ext:
        start=a*SECTOR;alloc=(b-a)*SECTOR;length=struct.unpack_from('>I',data,start)[0];need(1<=length<=alloc-4,'invalid record length');raw=data[start+4];need(not(raw&128),'external record');need(length>1,'missing internal payload');need(raw in(1,2,3),'unsupported codec');out[slot]=(raw,start+5,start+4+length,alloc,length)
    return out

def reference_chunk(index,rx,rz,cx,cz):
    need(all(type(v)is int and -(1<<31)<=v<(1<<31)for v in (cx,cz)),'invalid chunk coordinate');need((cx//32,cz//32)==(rx,rz),'foreign region');slot=(cx%32)+32*(cz%32);need(slot in index,'missing chunk');return index[slot]

def call_probe(binary,mode,path,rx,rz,cx,cz):
    p=subprocess.run([str(binary),mode,str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=60)
    need(p.returncode==0,'Rust probe rejected actual bounded region');return p.stdout

def validate_normal_workload(path,records):
    with Path(path).open('rb')as f:b=f.read(2*1024*1024+1)
    need(len(b)<=2*1024*1024,'prior aggregate report too large');r=json.loads(b);need(r.get('status')=='pass'and r.get('fixture')=='normal-world-section-workload'and r.get('scope')=='dedicated_server_no_players_no_rendering','prior workload not actual successful report');last=r['runs'][-1];need(last.get('phase')=='restart'and last.get('exit_code')==0,'prior final world not clean');w=last['closed_workload'];need(w['forced_ticket_proof']=={'forced_ticket_count':9,'forced_grid_exact':True},'prior exact force grid missing')
    expected=collections.Counter((x['compression'],x['stored_chunk_payload_bytes'],x['allocated_region_bytes'])for x in w['anonymized_chunk_storage_records']);need(expected==collections.Counter(records),'actual framing does not match prior independently measured aggregate storage');return True

def py_benchmark(data,rx,rz,cx,cz):
    ref=reference_chunk(reference_parse(data),rx,rz,cx,cz);expected=(ref[2]-ref[1]+ref[0])*REPS;samples=[]
    for _ in range(SAMPLES):
        begin=time.perf_counter_ns();check=0
        for _ in range(REPS):r=reference_chunk(reference_parse(data),rx,rz,cx,cz);check+=r[2]-r[1]+r[0]
        samples.append(time.perf_counter_ns()-begin);need(check==expected,'Python bench result mismatch')
    return samples,expected

def run(binary,world,previous,bench):
    root=Path(world)/'region';files={};records=[];hashes=[];codecs=collections.Counter();selected=0
    for cx,cz in GRID:
        rx,rz=cx//32,cz//32;k=(rx,rz)
        if k not in files:
            path=root/f'r.{rx}.{rz}.mca';data=read_bounded(path);index=reference_parse(data);files[k]=(path,data,index,cx,cz)
        path,data,index,_,_=files[k];codec,start,end,alloc,length=reference_chunk(index,rx,rz,cx,cz);meta=json.loads(call_probe(binary,'metadata',path,rx,rz,cx,cz));expect={'codec':codec,'payload_bytes':end-start,'record_length':length,'allocated_bytes':alloc,'occupied_records_validated':len(index)};need(type(meta)is dict and all(type(v)is int for v in meta.values())and meta==expect,'Rust actual metadata mismatch')
        private=call_probe(binary,'payload',path,rx,rz,cx,cz);need(len(private)==end-start,'Rust private payload length mismatch');ref_sha=hashlib.sha256(memoryview(data)[start:end]).digest();need(hashlib.sha256(private).digest()==ref_sha,'Rust/Python private payload SHA mismatch');hashes.append(ref_sha);records.append((codec,end-start,alloc));codecs[codec]+=1;selected+=1
    need(selected==9,'incomplete 9-chunk container proof');prior=validate_normal_workload(previous,records)if previous else None
    out={'status':'actual_container_exact','selected_chunks':selected,'distinct_regions':len(files),'occupied_records_validated_whole_regions':sum(len(v[2])for v in files.values()),'exact_metadata_matches':selected,'exact_payload_sha256_matches':len(hashes),'combined_payload_digest_sha256':hashlib.sha256(b''.join(hashes)).hexdigest(),'codec_histogram':{str(k):v for k,v in sorted(codecs.items())},'selected_payload_bytes_total':sum(x[1]for x in records),'selected_region_allocation_bytes_total':sum(x[2]for x in records),'prior_storage_aggregate_exact':prior,'decompression_performed':False,'nbt_parsed':False}
    if bench:
        rust=[];python=[]
        for (rx,rz),(path,data,index,cx,cz)in files.items():
            v=json.loads(call_probe(binary,'bench',path,rx,rz,cx,cz));p,check=py_benchmark(data,rx,rz,cx,cz);need(v.get('iterations')==REPS and v.get('check')==check and type(v.get('samples_ns'))is list and len(v['samples_ns'])==SAMPLES and all(type(n)is int and n>0 for n in v['samples_ns']),'Rust bench sample/check mismatch');rust.extend(n/REPS for n in v['samples_ns']);python.extend(n/REPS for n in p)
        out['benchmark']={'scope':'resident bytes whole-region framing validation + one lookup; no I/O/decompression/NBT, host only','iterations_per_sample':REPS,'samples_each':len(rust),'rust_median_ns_per_parse_lookup':round(statistics.median(rust),3),'python_reference_median_ns_per_parse_lookup':round(statistics.median(python),3),'rust_sample_ns_per_parse_range':[round(min(rust),3),round(max(rust),3)],'python_sample_ns_per_parse_range':[round(min(python),3),round(max(python),3)],'original_python_decompressing_read_region_not_benchmarked':True}
    return out

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',required=True);p.add_argument('--closed-world-dir',required=True);p.add_argument('--normal-workload-report');p.add_argument('--benchmark',action='store_true');a=p.parse_args()
    try:print(json.dumps(run(Path(a.binary),a.closed_world_dir,a.normal_workload_report,a.benchmark),sort_keys=True));return 0
    except(ValueError,OSError,KeyError,TypeError,subprocess.SubprocessError)as e:print(json.dumps({'status':'failed','error':str(e)[:160]}));return 1
if __name__=='__main__':raise SystemExit(main())
