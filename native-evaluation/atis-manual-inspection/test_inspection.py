#!/usr/bin/env python3
"""Independent authored fixtures; only aggregate JSON checked, never raw real world."""
import argparse,collections,hashlib,json,os,random,struct,subprocess,sys,tempfile
from pathlib import Path
sys.dont_write_bytecode=True
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parent/'anvil-typed-import'/'qa'))
from codec_oracle import MAX,NO_MAPPING,Cursor,decode_frame,encode_frame,raw_frame,crc,key
from oracle import MAPPING
from test_import_codec import key_length,patch

FIELDS=('entries','used_entries','unused_entries','cells','entries_with_properties',
        'used_entries_with_properties','cells_with_properties','palette_property_pairs','cell_property_pairs')
def property_count(raw):
    c=Cursor(raw);c.text();n=c.n('H')
    for _ in range(n):c.text();c.text()
    assert c.pos==len(raw)
    return n
def semantic_checksum(d):
    p=hashlib.sha256(b'OpenCore-anvil-import-palette-v1\0'+struct.pack('>H',len(d['palette'])))
    for k in d['palette']:p.update(struct.pack('>I',len(k)));p.update(k)
    return hashlib.sha256(b'OpenCore-anvil-import-section-v1\0'+struct.pack('>iii',*d['origin'])+p.digest()+bytes([d['bits']])+struct.pack('>I',len(d['packed']))+d['packed']).hexdigest()
def expected(frame,checksum=False):
    d=decode_frame(frame);freq=collections.Counter(d['indices']);counts=[dict.fromkeys(FIELDS,0)for _ in range(2)]
    for i,k in enumerate(d['palette']):
        c=counts[int(d['mapping'][i]==NO_MAPPING)];p=property_count(k);n=freq[i]
        c['entries']+=1;c['used_entries']+=int(n!=0);c['unused_entries']+=int(n==0);c['cells']+=n
        if p:c['entries_with_properties']+=1;c['used_entries_with_properties']+=int(n!=0);c['cells_with_properties']+=n
        c['palette_property_pairs']+=p;c['cell_property_pairs']+=p*n
    r={'status':'validated_read_only','wire_version':1,'registry_version':2,'registry_builtin_count':115,
       'cells':4096,'file_bytes':len(frame),'mapping_claims_included':d['claims'],'palette_entries':len(d['palette']),
       'mapped_storage':counts[0],'unsupported_storage':counts[1],'playable':False,'world_imported':False,'network':False}
    if checksum:r['local_section_checksum_sha256']=semantic_checksum(d)
    return r
def strict_equal(a,b):
    if type(a)!=type(b):return False
    if isinstance(a,dict):return a.keys()==b.keys()and all(strict_equal(a[k],b[k])for k in a)
    return a==b
def run(binary,path,checksum=False):
    args=[os.fsencode(binary)]
    if checksum:args.append(b'--checksum')
    return subprocess.run(args+[os.fsencode(path)],capture_output=True,timeout=45)
def accept(binary,path,frame,checksum=False):
    pathlib=Path(path);pathlib.write_bytes(frame);pathlib.chmod(0o600)
    p=run(binary,path,checksum);assert p.returncode==0 and not p.stderr,(p.returncode,p.stderr)
    r=json.loads(p.stdout);assert strict_equal(r,expected(frame,checksum))
    assert pathlib.read_bytes()==frame
    return r
def refuse(binary,path,frame=None):
    if frame is not None:Path(path).write_bytes(frame)
    p=run(binary,path);assert p.returncode!=0 and p.stdout==b'' and p.stderr.startswith(b'ATIS inspection refused: ')
    # Fixed error label only; no file/path/raw identity in stderr.
    assert not any(x in p.stderr for x in (b'private',b'example:',os.fsencode(path))),p.stderr
def run_tests(binary):
    good=bad=0
    with tempfile.TemporaryDirectory(prefix='atis-authored-')as temp:
        p=Path(temp)/'private-selected.atis'
        air=key(b'minecraft:air',[]);stone=key(b'minecraft:stone',[])
        # Exhaust all 115 storage builtin identities + same-name unknown,
        # delimiter keys, extra/missing/invalid props and explicit unknowns.
        extra=[key(b'example:air',[]),key(b'minecraft:water',[(b'level',b'8')]),key(b'minecraft:oak_log',[]),
               key(b'minecraft:stone',[(b'extra',b'1')]),key(b'minecraft:air',[(b'a=b',b'c')]),
               key(b'minecraft:air',[(b'a',b'b=c')]),key(b'example:typed',[(b'k',b''),(b'z',b' | =')])]
        keys=sorted(list(MAPPING)+extra);indices=[i%len(keys)for i in range(4096)]
        for claims in (False,True):
            frame=encode_frame((-30_000_000,29_999_984,16),keys,indices,claims)
            r=accept(binary,p,frame);good+=1
            assert r['mapped_storage']['entries']==115 and r['unsupported_storage']['entries']==len(extra)
            assert 'local_section_checksum_sha256' not in r
            q=accept(binary,p,frame,True);good+=1
            assert q['local_section_checksum_sha256']==semantic_checksum(decode_frame(frame))
        # Keep distinct unused unknown and exact builtin property states:
        # no coercion to air, no inference from entries alone.
        keys=sorted([air,stone,key(b'minecraft:oak_log',[(b'axis',b'x')]),extra[0],extra[-1]])
        indices=[keys.index(air)]*4000+[keys.index(extra[-1])]*96
        l=encode_frame((0,0,0),keys,indices,False);c=encode_frame((0,0,0),keys,indices,True)
        a=accept(binary,p,l,True);b=accept(binary,p,c,True);good+=2
        assert a['local_section_checksum_sha256']==b['local_section_checksum_sha256']
        assert a['mapped_storage']['used_entries']==1 and a['mapped_storage']['unused_entries']==2 and a['unsupported_storage']['used_entries']==1 and a['unsupported_storage']['cells']==96
        other=encode_frame((16,0,0),keys,indices);q=accept(binary,p,other,True);good+=1
        assert q['local_section_checksum_sha256']!=a['local_section_checksum_sha256']
        # Complete all 13 widths (including max palette, both profiles).
        rng=random.Random(4211)
        for n in (1,2,3,5,9,17,33,65,129,257,513,1025,2049,4096):
            palette=sorted(key(f'example:k{x:04}'.encode(),[])for x in range(n))
            vals=[rng.randrange(n)for _ in range(4096)]
            for claims in (False,True):
                r=accept(binary,p,encode_frame((16,-16,32),palette,vals,claims));good+=1
                assert r['mapped_storage']['cells']==0 and r['unsupported_storage']['cells']==4096
        # Full format cap, 8 MiB exact key bytes and 4096 palette entries.
        keys=[key_length(i,2048)for i in range(4096)]
        full=encode_frame((0,0,0),keys,list(range(4096)),True);assert len(full)==MAX
        r=accept(binary,p,full);good+=1
        assert r['unsupported_storage']['entries']==4096 and r['unsupported_storage']['used_entries']==4096
        refuse(binary,p,full+b'\0');bad+=1
        refuse(binary,p,patch(full,56,struct.pack('>I',8*1024*1024+1)));bad+=1
        del keys,full
        # Repaired CRC hostile: header/claims/registry/origin/counts,
        # truncation/trailing, duplicate/unsorted identity/property/index.
        keys=sorted([air,stone,extra[0]]);vals=[i%3 for i in range(4096)]
        valid=encode_frame((0,0,0),keys,vals,True);accept(binary,p,valid);good+=1
        for off,val in [(0,b'NOPE'),(4,b'\x02'),(5,b'\x02'),(6,b'\x03'),(7,b'\x01'),(8,b'\x00'*32),
                        (40,struct.pack('>i',1)),(44,struct.pack('>i',30_000_000)),(48,struct.pack('>i',-30_000_016)),
                        (52,b'\x00\x00'),(52,b'\x10\x01'),(54,b'\x00\x01'),(56,struct.pack('>I',1)),
                        (60,struct.pack('>I',1)),(64,b'\xff'*4)]:
            refuse(binary,p,patch(valid,off,val));bad+=1
        for n in (0,1,4,63,64,len(valid)-1):refuse(binary,p,valid[:n]);bad+=1
        refuse(binary,p,patch(valid,68,b'\xff',repair=False));bad+=1
        refuse(binary,p,crc(valid[:-4]+b'\0'));bad+=1
        refuse(binary,p,raw_frame((0,0,0),[air,air],b'\0'*512,1,True));bad+=1
        refuse(binary,p,raw_frame((0,0,0),[stone,air],b'\0'*512,1,False));bad+=1
        lean=encode_frame((0,0,0),keys,vals)
        body=bytearray(lean[:-4]);body[-1]|=0xc0;refuse(binary,p,crc(body));bad+=1
        for val in (0,3,115,256,65534):
            claims=[MAPPING.get(k,NO_MAPPING)for k in keys];claims[keys.index(extra[0])]=val
            refuse(binary,p,raw_frame((0,0,0),keys,decode_frame(valid)['packed'],2,True,claims));bad+=1
        for val in (3,NO_MAPPING,256):
            claims=[MAPPING.get(k,NO_MAPPING)for k in keys];claims[keys.index(air)]=val
            refuse(binary,p,raw_frame((0,0,0),keys,decode_frame(valid)['packed'],2,True,claims));bad+=1
        for k in [key(b'Minecraft:air',[]),key(b'a:',[]),key(b'a:b:c',[]),key(b'a:b',[(b'',b'v')]),
                  key(b'a:b',[(b'k',b'\xc0\x80')]),key(b'a:b',[(b'x',b'1'),(b'x',b'2')]),
                  # construct raw unsorted property fields manually (key() sorts)
                  struct.pack('>H',3)+b'a:b'+struct.pack('>H',2)+b'\0\1z\0\1v\0\1a\0\1v']:
            refuse(binary,p,raw_frame((0,0,0),[k],b'',0,False));bad+=1
        # Explicit local selection guard: final symlink, FIFO, directory,
        # oversized sparse and missing; invalid UTF-8 filename still exact.
        p.write_bytes(valid)
        q=Path(temp)/'private-link';q.symlink_to(p);refuse(binary,q);bad+=1
        fifo=Path(temp)/'private-fifo';os.mkfifo(fifo);refuse(binary,fifo);bad+=1
        refuse(binary,Path(temp));bad+=1
        refuse(binary,Path(temp)/'private-missing');bad+=1
        big=Path(temp)/'private-sparse'
        with big.open('wb')as f:f.truncate(MAX+1)
        refuse(binary,big);bad+=1
        raw_path=os.fsencode(temp)+b'/private-\xff.atis'
        with open(raw_path,'wb')as f:f.write(valid)
        r=run(binary,raw_path);assert r.returncode==0 and strict_equal(json.loads(r.stdout),expected(valid));good+=1
        # No file creation, writes or partial report for refused operations.
        assert p.read_bytes()==valid and q.is_symlink()
    return {'status':'synthetic_pass','valid_reports':good,'hostile_refusals':bad,'all_115_builtins':True,
            'all_widths':True,'exact_max_frame':True,'default_checksum_omitted':True,'local_checksum_exact':True,
            'unsupported_never_mapped':True,'source_unchanged':True}
if __name__=='__main__':
    a=argparse.ArgumentParser();a.add_argument('--binary',type=Path,required=True);v=a.parse_args()
    print(json.dumps(run_tests(v.binary.resolve()),sort_keys=True))
