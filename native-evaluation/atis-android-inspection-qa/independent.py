#!/usr/bin/env python3
"""Independent authored ATIS frames + exact 28-int JNI aggregate oracle.
Uses fixed published v2 identity table only, independent packing/checksum and
expected counts from authored identities/cells, not native decoder output.
No raw data emitted. Existing closed fixture is read-only optional.
"""
import argparse,collections,contextlib,hashlib,io,json,random,runpy,struct,subprocess,sys,tempfile,zlib
from pathlib import Path
H=Path(__file__).resolve().parent;N=H.parent;CAP=262144;MIN=72
with contextlib.redirect_stdout(io.StringIO()):spec=runpy.run_path(str(N/'state-registry-v2/fingerprint_oracle.py'))
FP=bytes.fromhex(spec['builtin']);UNKNOWN=65535;CELLS=4096

def text(b):return struct.pack('>H',len(b))+b
def identity(name,props=()):
    k=text(name)+struct.pack('>H',len(props))+b''.join(text(a)+text(b)for a,b in sorted(props));return (k,len(props))
def from_line(line):
    name,*props=line.encode('ascii').split(b'\t');return identity(name,[tuple(x.split(b'=',1))for x in props])
BUILTINS=[from_line(line)for line in spec['lines']];INDEX={k:i for i,(k,n)in enumerate(BUILTINS)}
assert len(INDEX)==115

def crc(b):return bytes(b)+struct.pack('>I',zlib.crc32(b)&0xffffffff)
def framed(entries,indices,origin=(-16,-64,16),claims=False,claims_values=None,packed=None):
    # Caller-specified palette order allows deliberate hostile duplicate/order.
    n=len(entries);bits=(n-1).bit_length();keys=[x[0]for x in entries]
    if packed is None:
        # Independent Python integer bit stream, not Rust index method.
        a=0
        for i,k in enumerate(indices):a|=k<<(i*bits)
        packed=a.to_bytes(512*bits,'little')
    flags=int(claims);payload=bytearray(struct.pack('>4sBBBB32siiiHHII',b'ATIS',1,flags,bits,0,FP,*origin,n,0,sum(map(len,keys)),len(packed)))
    for i,k in enumerate(keys):
        payload+=struct.pack('>I',len(k))+k
        if claims:payload+=struct.pack('>H',INDEX.get(k,UNKNOWN)if claims_values is None else claims_values[i])
    return crc(payload+packed)

def expected(entries,indices,frame,claims):
    lanes=[[0]*9 for _ in range(2)];freq=collections.Counter(indices)
    for i,(k,props)in enumerate(entries):
        lane=lanes[int(k not in INDEX)];count=freq[i]
        lane[0]+=1;lane[1]+=int(count>0);lane[2]+=int(count==0);lane[3]+=count
        lane[4]+=int(props>0);lane[5]+=int(props>0 and count>0);lane[6]+=count*int(props>0);lane[7]+=props;lane[8]+=props*count
    assert lanes[0][3]+lanes[1][3]==CELLS and lanes[0][0]+lanes[1][0]==len(entries)
    return [1,0,1,2,115,CAP,CELLS,len(frame),int(claims),len(entries)]+lanes[0]+lanes[1]
def refused(status):return [1,status,1,2,115,CAP]+[-1]*22

def key_of_size(i,size):
    # Independently construct exact canonical key size <=64 props,
    # each 3-byte unique key, values0..256, target about16KiB/key.
    name=f'qa:k{i:02}'.encode();remaining=size-4-len(name);count=(remaining+262)//263
    assert 1<=count<=64 and remaining>=7*count
    rem=remaining-7*count;props=[]
    for j in range(count):
        v=min(256,rem);rem-=v;props.append((f'p{j:02}'.encode(),b'x'*v))
    assert rem==0
    e=identity(name,props);assert len(e[0])==size;return e

def exact_size(size,claims):
    n=16;key_bytes=size-68-n*(6 if claims else 4)-512*4;quot,r=divmod(key_bytes,n)
    entries=sorted(key_of_size(i,quot+int(i<r))for i in range(n));idx=[(i*7+i//16)%n for i in range(CELLS)]
    frame=framed(entries,idx,claims=claims);assert len(frame)==size;return entries,idx,frame

def patch(frame,off,value,fix=True):
    b=bytearray(frame[:-4]);b[off:off+len(value)]=value;return crc(b)if fix else bytes(b)+frame[-4:]

def cases():
    good=[];bad=[]
    def add(label,e,ix,claims=False,origin=(-16,-64,16)):
        e=sorted(e);f=framed(e,ix,origin,claims);assert len(f)<=CAP;good.append((label,f,expected(e,ix,f,claims)))
    extras=[identity(b'qa:unknown'),identity(b'example:air'),identity(b'minecraft:water',[(b'level',b'8')]),identity(b'minecraft:oak_log',[]),identity(b'minecraft:stone',[(b'extra',b'1')]),identity(b'qa:delimiter',[(b'a=b',b'c')]),identity(b'qa:delimiter',[(b'a',b'b=c')]),identity(b'qa:props',[(b'a',b''),(b'c',b'? |')])]
    for claims in (False,True):
        e=sorted(BUILTINS+extras);n=len(e);add('all-builtins-with-extras',e,[(i*29+i//n)%n for i in range(CELLS)],claims,(-30000000,29999984,0))
        add('every-cell-unknown',extras,[0]*CELLS,claims)
        e=sorted([BUILTINS[0],BUILTINS[9],BUILTINS[3],extras[-1],extras[0]]);ix=[e.index(BUILTINS[0])]*4000+[e.index(extras[-1])]*96;add('unused-mapped-and-unknown',e,ix,claims)
        add('all-air', [BUILTINS[0]],[0]*CELLS,claims)
        for n in (1,2,3,5,9,17,33,65,129,257,513,1025,2049,4096):
            e=sorted(identity(f'qa:w{i:04}'.encode())for i in range(n));rng=random.Random(9823+n);add('every-index-width',e,[rng.randrange(n)for _ in range(CELLS)],claims)
        for size in (CAP-1,CAP):
            e,idx,f=exact_size(size,claims);good.append(('exact-policy-boundary-valid',f,expected(e,idx,f,claims)))
        e,idx,f=exact_size(CAP+1,claims);bad.append(('valid-over-policy-cap',f,refused(2)))
    # Mixed profile with weighted 64 properties repeated across all cells.
    e=[identity(b'qa:many',[(f'p{i:02}'.encode(),b'v')for i in range(64)])];add('weighted-max-properties',e,[0]*CELLS,True)
    base=sorted([BUILTINS[0],BUILTINS[3],extras[0]]);ix=[i%3 for i in range(CELLS)];f=framed(base,ix,claims=True)
    bad.append(('null',None,refused(1)))
    for n in (0,1,4,63,64,71):bad.append(('policy-too-short',bytes(n),refused(2)))
    for n in (72,80,len(f)-1):bad.append(('truncated-in-policy',f[:n],refused(4)))
    for off,val,status in [(0,b'NOPE',5),(4,b'\x02',6),(5,b'\x02',7),(6,b'\x03',4),(7,b'\x01',7),(8,b'\xff'*32,8),(40,struct.pack('>i',1),9),(44,struct.pack('>i',30000000),9),(48,struct.pack('>i',-30000016),9),(52,b'\0\0',4),(52,b'\x10\x01',4),(54,b'\0\1',7),(56,struct.pack('>I',1),4),(60,struct.pack('>I',1),4),(64,b'\xff'*4,11)]:bad.append(('repaired-crc-header',patch(f,off,val),refused(status)))
    bad.append(('wrong-crc',patch(f,72,b'\xff',False),refused(10)));bad.append(('trailing-repaired-crc',crc(f[:-4]+b'\0'),refused(4)))
    # Explicit valid grammar with invalid palette order/duplicate, claims,
    # out-of-range local index; repaired CRC cannot grant authority.
    for keys in ([BUILTINS[0],BUILTINS[0]],list(reversed(base))):bad.append(('bad-palette-order',framed(keys,[0]*CELLS,claims=True),refused(12)))
    for key_i,wrong in [(base.index(extras[0]),x)for x in (0,3,115,256,65534)]+[(base.index(BUILTINS[0]),x)for x in (3,UNKNOWN,256)]:
        cv=[INDEX.get(k,UNKNOWN)for k,_ in base];cv[key_i]=wrong;bad.append(('bad-claim',framed(base,ix,claims=True,claims_values=cv),refused(13)))
    bad.append(('bad-local-index',framed(base,ix[:-1]+[3],claims=False),refused(14)))
    # Malformed key framing/ASCII/duplicate property/unsorted property.
    malformed=[identity(b'Minecraft:air'),identity(b'qa:'),identity(b'qa:a:b'),identity(b'qa:a',[(b'',b'v')]),identity(b'qa:a',[(b'k',b'\xc0\x80')]),identity(b'qa:a',[(b'x',b'1'),(b'x',b'2')]),identity(b'qa:a',[(b'p'*257,b'v')]),(text(b'qa:a')+b'\0\2'+text(b'z')+text(b'1')+text(b'a')+text(b'2'),2)]
    for e in malformed:bad.append(('bad-key',framed([e],[0]*CELLS),refused(11)))
    return good,bad

def host_expected(n):
    fields=('entries','used_entries','unused_entries','cells','entries_with_properties','used_entries_with_properties','cells_with_properties','palette_property_pairs','cell_property_pairs')
    return {'status':'validated_read_only','wire_version':1,'registry_version':2,'registry_builtin_count':115,'cells':4096,'file_bytes':n[7],'mapping_claims_included':bool(n[8]),'palette_entries':n[9],'mapped_storage':dict(zip(fields,n[10:19])),'unsupported_storage':dict(zip(fields,n[19:28])),'playable':False,'world_imported':False,'network':False}
def exact(a,b):return type(a)is type(b)and (a.keys()==b.keys()and all(exact(a[k],b[k])for k in a)if isinstance(a,dict)else a==b)

def actual_frames(codec,world,report):
    # Private restored marker only. Cross-check both independent prior NBT
    # parsers and exact complete cell identity before aggregate generation.
    sys.path.insert(0,str(N/'mc-headless'));sys.path.insert(0,str(N/'anvil-typed-import/qa'));sys.path.insert(0,str(N/'anvil-nbt/qa'))
    from anvil_probe import read_region,parse_chunk
    from reference import expected as nbt_expected
    from codec_oracle import parse_roundtrip,exact_source,Cursor
    r=json.loads(Path(report).read_text());assert r['status']=='pass'and r['fixture']=='supported-marker'and r['jar']['sha1']=='6bce4ef400e4efaa63a13d5e6f6b500be969ef81'and [x['phase']for x in r['runs']]==['first','restart']and all(x['exit_code']==0 and x['blocks_verified'] is True and x['ready']is True for x in r['runs'])
    f=Path(world)/'region'/'r.0.0.mca';st=f.stat();nbt=read_region(f,0,0);prior=parse_chunk(nbt,0,0);_,refs,version,_=nbt_expected(nbt,0,0);assert version==4440
    proc=subprocess.run([str(codec),'roundtrip',str(f),'0','0','0','0'],capture_output=True,timeout=30);assert proc.returncode==0
    _,secs=parse_roundtrip(proc.stdout);s=secs[6];out=[]
    for var in s['variants']:
        d=var['decoded'];raw=var['encoded'];assert exact_source(d,refs[6],(0,96,0),prior[6])[:2]==(4096,0) and len(raw)<=CAP
        entries=[]
        for k in d['palette']:
            c=Cursor(k);c.text();n=c.n('H');entries.append((k,n))
        ix=d['indices'];n=expected(entries,ix,raw,d['claims']);assert n[10:19]==[3,3,0,4096,0,0,0,0,0] and n[19:]==[0]*9
        assert collections.Counter(d['mapping'][i]for i in ix)=={0:4087,3:8,4:1};out.append(('actual-private-marker',raw,n))
    end=f.stat();assert (st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns)==(end.st_dev,end.st_ino,end.st_size,end.st_mtime_ns,end.st_ctime_ns)and read_region(f,0,0)==nbt
    return out

def run(a):
    good,bad=cases();actual=[]
    if a.codec:
        assert a.closed and a.report;actual=actual_frames(a.codec,a.closed,a.report)
    # Existing independent host inspector may accept valid > Android cap;
    # compare all admitted and two exact +1 frames, not hostile metadata.
    checks=0
    with tempfile.TemporaryDirectory(prefix='atis-narrow-private-')as t:
        f=Path(t)/'fixture.atis'
        for label,raw,n in good+actual:
            f.write_bytes(raw);proc=subprocess.run([str(a.host),str(f)],capture_output=True,timeout=30);assert proc.returncode==0 and not proc.stderr and exact(json.loads(proc.stdout),host_expected(n)) and f.read_bytes()==raw;checks+=1
        for label,raw,n in bad:
            if label=='valid-over-policy-cap':
                f.write_bytes(raw);proc=subprocess.run([str(a.host),str(f)],capture_output=True,timeout=30);assert proc.returncode==0 and len(raw)==CAP+1 and json.loads(proc.stdout)['file_bytes']==CAP+1;checks+=1
    items=good+bad+actual
    # Repeat a known success and known refusal after all input to catch sticky
    # native state or previous result reuse. No native handle persisted.
    items+= [good[0],bad[-1],good[-1],bad[0]]
    request=bytearray(struct.pack('>II',0x51414931,len(items)))
    for _,raw,n in items:request+=struct.pack('>i',-1 if raw is None else len(raw));request+=raw or b''
    proc=subprocess.run([str(a.java),'-Xcheck:jni','-Djava.library.path='+str(a.dso_dir),'-cp',str(a.classes),'io.opencore.voxelpreview.InspectionHarness'],input=request,capture_output=True,timeout=120)
    assert proc.returncode==0 and not proc.stderr and len(proc.stdout)==8+len(items)*(4+112),'native result transport failure'
    magic,count=struct.unpack_from('>II',proc.stdout);assert magic==0x51414f31 and count==len(items);pos=8
    for label,raw,n in items:
        size=struct.unpack_from('>i',proc.stdout,pos)[0];got=list(struct.unpack_from('>28i',proc.stdout,pos+4));pos+=116
        assert size==28 and got==n,'exact status/aggregate mismatch in '+label
    assert pos==len(proc.stdout)
    status=collections.Counter(n[1]for _,_,n in bad)
    return {'status':'pass','scope':'independent_actual_host_JNI_read_only_ATIS_narrow_policy_not_android_device','valid_synthetic_frames':len(good),'hostile_synthetic_frames':len(bad),'repeat_sequence_calls':4,'actual_private_marker_profiles':len(actual),'exact_actual_marker_cells_per_profile':4096 if actual else 0,'native_exact_int_lanes_each':28,'total_jni_calls':len(items),'existing_host_inspector_crosschecks':checks,'valid_exact_cap_frames':2,'valid_cap_plus_one_refusals':2,'android_policy_bytes':CAP,'refusal_status_counts':dict(sorted(status.items())),'invalid_result_no_partial_data':True,'input_immutable_java_arrays':True,'raw_data_published':False,'network':False,'gameplay_activated':False,'physical_device_run':False}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('java','classes','dso-dir','host'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('codec','closed','report'):p.add_argument('--'+n,type=Path)
    a=p.parse_args()
    try:print(json.dumps(run(a),indent=2,sort_keys=True));return 0
    except (AssertionError,ValueError,TypeError,KeyError,IndexError,OSError,subprocess.SubprocessError)as e:print(json.dumps({'status':'failed','scope':'private independent JNI oracle','reason':str(e) if isinstance(e,AssertionError) else 'private gate failed'}));return 1
if __name__=='__main__':raise SystemExit(main())
