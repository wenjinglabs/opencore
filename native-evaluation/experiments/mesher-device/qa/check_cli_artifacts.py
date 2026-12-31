#!/usr/bin/env python3
"""Independent structure/report mutation tests. Never executes the ARM artifact.
Usage: python3 check_cli_artifacts.py check_elf.py validate.py arm_elf host_report.json"""
from pathlib import Path
import hashlib,struct,subprocess,sys,json,tempfile,copy,os
elf_check,report_check,artifact,report=(Path(p).resolve() for p in sys.argv[1:])
data=artifact.read_bytes()
assert hashlib.sha256(data).hexdigest()=="a0659f998f2fa440b8f65305d2513d871db873457228f95bade6e8491db050f4"
off=struct.unpack_from('<Q',data,32)[0];ents,n=struct.unpack_from('<HH',data,54)
headers=[(off+i*ents,struct.unpack_from('<IIQQQQQQ',data,off+i*ents)) for i in range(n)]
loads=[(o,h) for o,h in headers if h[0]==1]
assert len(loads)==4
# Verify actual mapped page ranges, not just each p_align.
pages=[]
for o,(_,fl,f,v,p,fs,ms,a) in loads:
    assert a==16384 and (v-f)%a==0 and fs<=ms and f+fs<=len(data) and (fl&3)!=3
    pages.append((v//16384,(v+ms+16383)//16384))
pages.sort()
assert all(x[1]<=y[0] for x,y in zip(pages,pages[1:]))
print("actual four 16KiB PT_LOAD page-index ranges (end exclusive):",pages)
def run(script,path,extra=(),opt=False):
    r=subprocess.run([sys.executable]+(['-O'] if opt else [])+[str(script),*extra,str(path)],capture_output=True,text=True)
    return r.returncode,r.stdout,r.stderr
def require_fail(script,path,case,extras=(),opt=False):
    rc,out,err=run(script,path,extras,opt)
    assert rc !=0,(case,out,err)
    # Invalid report must emit no partial metrics; ELF validation shouldn't emit success line either.
    assert not out.strip(),(case,out)
def mutation(buf,fmt,offset,value):
    b=bytearray(buf);struct.pack_into(fmt,b,offset,value);return b
with tempfile.TemporaryDirectory() as d:
    d=Path(d); test=d/'elf'
    rc,out,err=run(elf_check,artifact);assert rc==0,(out,err)
    require_fail(elf_check,artifact,'optimized python ELF',opt=True)
    pt_exec_off,pt_exec=next((o,h) for o,h in loads if h[1]&1)
    interp_off,interp=next((o,h) for o,h in headers if h[0]==3)
    dyn_off,dyn=next((o,h) for o,h in headers if h[0]==2)
    eof=loads[0][0]
    changes=[
      ("wrong ELF class",mutation(data,'<B',4,1)),
      ("wrong ABI",mutation(data,'<H',18,62)),
      ("non-PIE",mutation(data,'<H',16,2)),
      ("zero entry",mutation(data,'<Q',24,0)),
      ("entry outside load",mutation(data,'<Q',24,2**64-1)),
      ("phnum zero",mutation(data,'<H',56,0)),
      ("PH table outside file",mutation(data,'<Q',32,len(data))),
      ("low alignment",mutation(data,'<Q',pt_exec_off+48,4096)),
      ("non-power-two alignment",mutation(data,'<Q',pt_exec_off+48,32767)),
      ("misaligned virtual address",mutation(data,'<Q',pt_exec_off+16,pt_exec[3]+1)),
      ("writable executable",mutation(data,'<I',pt_exec_off+4,7)),
      ("no executable load",mutation(data,'<I',pt_exec_off+4,4)),
      ("invalid filesz>memsz",mutation(data,'<Q',pt_exec_off+40,1)),
      ("segment outside file",mutation(data,'<Q',pt_exec_off+32,len(data))),
      ("virtual overflow",mutation(data,'<Q',pt_exec_off+40,2**64-1)),
      ("absent interpreter",mutation(data,'<I',interp_off,0)),
      ("wrong interpreter",mutation(data,'<B',interp[2]+1,ord('X'))),
      ("absent dynamic",mutation(data,'<I',dyn_off,0)),
      ("empty dynamic",mutation(data,'<Q',dyn_off+32,0)),
    ]
    for tag,b in changes:
        test.write_bytes(b);require_fail(elf_check,test,tag)
    print("ELF gate:",len(changes),"negative structures rejected, -O rejected; actual linked artifact passed.")
    r=json.loads(report.read_text())
    rc,out,err=run(report_check,report,('--host',));assert rc==0,(out,err)
    rc,out,err=run(report_check,report,('--host',),opt=True); assert rc==0,(out,err)
    require_fail(report_check,report,'host pretending android')
    f=d/'report.json'
    def put(x):f.write_text(json.dumps(x,separators=(',',':')))
    bads=[]
    def change(tag,path,val):
      x=copy.deepcopy(r);p=x
      for k in path[:-1]:p=p[k]
      p[path[-1]]=val;bads.append((tag,x))
    sample=['results',0,'samples',0]
    for val in [False,-1,0,1.5,float('nan'),float('inf'),2**64]:
        change('invalid CPU sample '+str(val),sample+['a_ns'],val)
    change('unknown status',['status'],'partial')
    change('bad wall',['elapsed_wall_ms'],0)
    change('CPU exceeds wall',['elapsed_wall_ms'],1)
    change('invalid order',sample+['order'],'BA')
    change('digest changed',['results',-1,'output_digest_hex'],'deadbeef')
    change('invalid fills',['results',0,'section_fills'],1)
    change('missing result',['results'],r['results'][:-1])
    change('duplicate result',['results',0],r['results'][1])
    change('bad target',['target_arch'],'aarch64')
    x=copy.deepcopy(r);x['results'][0]['samples'][0]['unrecognized']=1;bads.append(('unknown sample field',x))
    for tag,x in bads:
      put(x);require_fail(report_check,f,tag,('--host',));require_fail(report_check,f,tag,('--host',),opt=True)
    f.write_text('{"schema_version":0,'+json.dumps(r)[1:])
    require_fail(report_check,f,'duplicate key',('--host',))
    f.write_text(' '*65537)
    require_fail(report_check,f,'oversize report',('--host',))
    # Numeric wall bound is floor-ms; synthetic boundary intentionally not an executed report.
    x=copy.deepcopy(r)
    total=sum(sample['a_ns']+sample['b_ns'] for item in x['results'] for sample in item['samples'])
    floor=total//1_000_000
    x['elapsed_wall_ms']=max(1,floor)
    put(x);rc,out,err=run(report_check,f,('--host',));assert rc==0,(out,err)
    x['elapsed_wall_ms']=max(1,floor-2)
    put(x);require_fail(report_check,f,'just below CPU wall budget',('--host',))
    print("Report gate:",len(bads)+4,"negative forms rejected with assertions enabled and all field mutations also rejected under -O; genuine host report accepted; boundary checked.")
