"""Independent imported typed-section frame checker (private local QA only)."""
import contextlib,hashlib,io,runpy,struct,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent.parent/'anvil-nbt'/'qa'))
from reference import expected,Tree,text,need
# Reuse published independent registry source oracle, never interpret unknown
# actual names as extensions. Its output is suppressed (static builtin digest).
with contextlib.redirect_stdout(io.StringIO()):
    BUILTIN=runpy.run_path(str(HERE.parent.parent/'state-registry-v2'/'fingerprint_oracle.py'))
BUILTIN_FP=bytes.fromhex(BUILTIN['builtin'])
def key(name,props):
    return text(name)+struct.pack('>H',len(props))+b''.join(text(k)+text(v)for k,v in sorted(props))
def linekey(line):
    name,*p=line.encode('ascii').split(b'\t');props=[tuple(v.split(b'=',1))for v in p];return key(name,props)
MAPPING={linekey(line):i for i,line in enumerate(BUILTIN['lines'])}
assert len(MAPPING)==115
NO_MAPPING=65535
def palette_keys(frame):
    c=Tree(frame);n=c.unpack('>H');out=[]
    for _ in range(n):
        start=c.p;c.text();p=c.unpack('>H')
        for _ in range(p):c.text();c.text()
        out.append(bytes(c.data[start:c.p]))
    need(c.p==len(frame),'palette frame trailing');return out

class Wire:
    def __init__(self,data):
        need(len(data)<=10*1024*1024,'oversized private frame');self.data=data;self.p=0
    def take(self,n):
        need(0<=n<=len(self.data)-self.p,'truncated private frame');p=self.p;self.p+=n;return self.data[p:self.p]
    def n(self,fmt):return struct.unpack('>'+fmt,self.take(struct.calcsize('>'+fmt)))[0]
    def bool(self):
        v=self.n('B');need(v in(0,1),'flag');return bool(v)
def parse_wire(data):
    c=Wire(data);need(c.take(4)==b'ATI1','magic');need(c.take(32)==BUILTIN_FP,'builtin fingerprint')
    shared=c.n('I');n=c.n('H');need(0<shared<1024*1024 and 0<=n<=128,'shared table/sections cap')
    out={}
    for _ in range(n):
        y=c.n('b');need(y not in out,'duplicate section')
        if not c.bool():out[y]=None;continue
        origin=tuple(c.n('i')for _ in range(3));source_n=c.n('H');n=c.n('H');bits=c.n('B')
        need(1<=n<=source_n<=4096 and bits==(n-1).bit_length(),'palette/bits cap')
        fp=c.take(32);section_fp=c.take(32)
        memory=tuple(c.n('I')for _ in range(7));coverage=tuple(c.n('H')for _ in range(4))
        palette=[];mapping=[]
        for _ in range(n):
            k=c.take(c.n('I'));need(4<=len(k)<=4+256+64*(4+2*256),'key size')
            palette.append(k);mapping.append(c.n('H'))
        packed=c.take(c.n('I'));need(len(packed)==512*bits,'packed length')
        out[y]={'origin':origin,'source_n':source_n,'palette':palette,'mapping':mapping,'bits':bits,'fp':fp,'section_fp':section_fp,'memory':memory,'coverage':coverage,'packed':packed}
    need(c.p==len(data),'trailing private frame');return shared,out

def source_indices(n,words):
    if words is None or len(words)==0:
        need(n==1,'missing source words');return [0]*4096
    bits=max(4,(n-1).bit_length());per=64//bits;mask=(1<<bits)-1
    packed=struct.unpack('>'+str(len(words)//8)+'Q',words)
    vals=[(packed[i//per]>>(bits*(i%per)))&mask for i in range(4096)]
    need(all(v<n for v in vals),'source index');return vals

def local_indices(bits,packed):
    if bits==0:return [0]*4096
    # Independent bitstream extraction, not Rust's byte-window algorithm.
    value=int.from_bytes(packed,'little');mask=(1<<bits)-1
    return [(value>>(i*bits))&mask for i in range(4096)]

def validate_section(actual,ref,origin,old=None):
    n,frame,words=ref;source=palette_keys(frame);unique=sorted(set(source))
    expected_mapping=[MAPPING.get(k,NO_MAPPING)for k in unique]
    need(actual['origin']==origin and actual['source_n']==n,'origin/source count mismatch')
    need(actual['palette']==unique and len(set(actual['palette']))==len(unique),'canonical palette mismatch')
    need(actual['mapping']==expected_mapping,'builtin classification mismatch')
    source_ix=source_indices(n,words);local=local_indices(actual['bits'],actual['packed'])
    need(all(i<len(unique)for i in local),'local index out of range')
    expected_cells=[source[i]for i in source_ix]
    got_cells=[unique[i]for i in local]
    need(expected_cells==got_cells,'exact canonical cell mismatch')
    if old is not None:
        old_keys=[key(e['id'].encode('ascii'),[(k.encode('ascii'),v.encode('ascii'))for k,v in e['properties'].items()])for e in old.entries]
        need(old_keys==source and all(old.index_at(i)==j for i,j in enumerate(source_ix)),'prior strict NBT parser differs')
    known_entries=sum(x!=NO_MAPPING for x in expected_mapping)
    known_cells=sum(MAPPING.get(k,NO_MAPPING)!=NO_MAPPING for k in expected_cells)
    need(actual['coverage']==(known_cells,4096-known_cells,known_entries,len(unique)-known_entries),'coverage counters differ')
    h=hashlib.sha256(b'OpenCore-anvil-import-palette-v1\0'+struct.pack('>H',len(unique)))
    for k in unique:h.update(struct.pack('>I',len(k)));h.update(k)
    need(h.digest()==actual['fp'],'palette fingerprint mismatch')
    section_hash=hashlib.sha256(b'OpenCore-anvil-import-section-v1\0'+struct.pack('>iii',*origin)+h.digest()+bytes((actual['bits'],))+struct.pack('>I',len(actual['packed']))+actual['packed']).digest()
    need(section_hash==actual['section_fp'],'section fingerprint mismatch')
    clen,ccap,pcap,ilen,icap,scratch,peak=actual['memory']
    need(clen==sum(map(len,unique)) and clen<=ccap<=8*1024*1024 and ilen==len(actual['packed'])<=icap<=6144 and pcap>=len(unique)*10 and scratch>=n*13 and peak>=ccap+pcap+icap+scratch,'memory accounting')
    if n==len(unique):need(peak==ccap+pcap+icap+scratch,'unexpected no-dedup peak')
    if old is not None:need(len(got_cells)==4096,'incomplete actual coverage')
    return {'known_entries':known_entries,'unsupported_entries':len(unique)-known_entries,'known_cells':known_cells,'unsupported_cells':4096-known_cells,'source_entries':n,'local_entries':len(unique),'duplicates':n-len(unique),'retained':ccap+pcap+icap,'peak':peak,'canonical_bytes':clen,'canonical_capacity':ccap,'palette_capacity':pcap,'packed_bytes':ilen,'packed_capacity':icap,'scratch_capacity':scratch,'bits':actual['bits']}
