"""Independent bounded ATIS section exchange encoder/decoder for private QA."""
import hashlib,re,struct,zlib
from oracle import MAPPING,NO_MAPPING,BUILTIN_FP,palette_keys,source_indices,local_indices,key
from reference import need,MAX_NBT
HEADER=64
MAX=HEADER+MAX_NBT+6*4096+6144+4
MAGIC=b'ATIS'
ID=re.compile(rb'[a-z0-9_.-]+:[a-z0-9/._-]+\Z')
class Cursor:
    def __init__(self,data):self.data=data;self.pos=0
    def take(self,n):
        need(0<=n<=len(self.data)-self.pos,'truncated');p=self.pos;self.pos+=n;return self.data[p:self.pos]
    def n(self,code):return struct.unpack('>'+code,self.take(struct.calcsize('>'+code)))[0]
    def text(self):return self.take(self.n('H'))
    def flag(self):
        v=self.n('B');need(v in(0,1),'flag');return bool(v)
def printable(raw):return len(raw)<=256 and all(32<=x<=126 for x in raw)
def verify_key(raw):
    c=Cursor(raw);name=c.text();need(1<=len(name)<=256 and ID.fullmatch(name) is not None,'resource identity')
    count=c.n('H');need(count<=64,'property count');props=[(c.text(),c.text())for _ in range(count)]
    need(c.pos==len(raw)and all(k and printable(k)and printable(v)for k,v in props),'key field')
    need(all(a[0]<b[0]for a,b in zip(props,props[1:])),'property order/duplicate')
    need(key(name,props)==raw,'noncanonical key')
def decode_frame(frame):
    need(HEADER+8<=len(frame)<=MAX,'total cap')
    body=frame[:-4];need(zlib.crc32(body)&0xffffffff==struct.unpack('>I',frame[-4:])[0],'CRC')
    magic,v,flags,bits,reserved,registry,*rest=struct.unpack('>4sBBBB32siiiHHII',body[:HEADER])
    origin=tuple(rest[:3]);n,r,key_bytes,packed_len=rest[3:]
    need(magic==MAGIC and v==1 and flags in(0,1)and reserved==r==0,'header')
    need(registry==BUILTIN_FP,'registry')
    need(all(-30_000_000<=x<=29_999_985 and x%16==0 for x in origin),'origin')
    need(1<=n<=4096 and bits==(n-1).bit_length()and packed_len==512*bits and 0<=key_bytes<=MAX_NBT,'counts')
    need(len(frame)==HEADER+4+n*(4+2*flags)+key_bytes+packed_len,'total length')
    c=Cursor(body);c.take(HEADER);palette=[];mapping=[]
    for _ in range(n):
        entry=c.take(c.n('I'));verify_key(entry)
        need(not palette or entry>palette[-1],'palette order')
        palette.append(entry);mapped=MAPPING.get(entry,NO_MAPPING)
        if flags:need(c.n('H')==mapped,'claimed mapping')
        mapping.append(mapped)
    need(sum(map(len,palette))==key_bytes,'key total')
    packed=c.take(packed_len);need(c.pos==len(body),'trailing')
    indices=local_indices(bits,packed);need(all(0<=i<n for i in indices),'local index')
    return {'origin':origin,'palette':palette,'mapping':mapping,'indices':indices,'packed':packed,'claims':bool(flags),'bits':bits,'key_bytes':key_bytes}
def crc(body):return bytes(body)+struct.pack('>I',zlib.crc32(body)&0xffffffff)
def raw_frame(origin,keys,packed,bits,claims=False,raw_claims=None,fp=BUILTIN_FP):
    # Intentionally permits adversarial noncanonical arguments for rejection tests.
    n=len(keys);body=bytearray(struct.pack('>4sBBBB32siiiHHII',MAGIC,1,int(claims),bits,0,fp,*origin,n,0,sum(map(len,keys)),len(packed)))
    if raw_claims is None:raw_claims=[MAPPING.get(k,NO_MAPPING)for k in keys]
    for i,k in enumerate(keys):
        body+=struct.pack('>I',len(k))+k
        if claims:body+=struct.pack('>H',raw_claims[i])
    body+=packed;return crc(body)
def encode_frame(origin,keys,indices,claims=False):
    bits=(len(keys)-1).bit_length()
    need(len(indices)==4096 and all(0<=i<len(keys)for i in indices),'indices')
    # Pack independent integer bit stream.
    packed=sum(v<<(bits*i)for i,v in enumerate(indices)).to_bytes(bits*512,'little')
    return raw_frame(origin,keys,packed,bits,claims)
def identities(decoded):
    return [decoded['palette'][i]for i in decoded['indices']]
def exact_source(decoded,ref,origin,old=None):
    n,frame,words=ref;src=palette_keys(frame);local=sorted(set(src));src_ix=source_indices(n,words)
    need(decoded['origin']==origin and decoded['palette']==local,'canonical palette/origin')
    need(identities(decoded)==[src[i]for i in src_ix],'canonical cell mismatch')
    if old is not None:
        other=[key(x['id'].encode('ascii'),[(k.encode('ascii'),v.encode('ascii'))for k,v in x['properties'].items()])for x in old.entries]
        need(other==src and all(old.index_at(i)==j for i,j in enumerate(src_ix)),'independent NBT parser discrepancy')
    known_cells=sum(decoded['mapping'][i]!=NO_MAPPING for i in decoded['indices'])
    return known_cells,4096-known_cells,len(local),sum(map(len,local))
def parse_roundtrip(data):
    need(len(data)<=2*MAX_NBT+4*1024*1024,'private combined pipe size')
    c=Cursor(data);need(c.take(4)==b'ATQ1','QA magic');shared=c.n('I');count=c.n('H')
    need(0<shared<1024*1024 and count<=128,'QA count/table');out={}
    for _ in range(count):
        y=c.n('b');need(y not in out,'duplicate Y')
        if not c.flag():out[y]=None;continue
        old_cap,old_peak=c.n('I'),c.n('I');variants=[]
        for expected_claims in (False,True):
            enc_cap,dec_cap,dec_peak,reenc_cap,length=(c.n('I')for _ in range(5))
            need(length<=MAX,'variant cap')
            frame=c.take(length);decoded=decode_frame(frame)
            need(decoded['claims']==expected_claims,'profile')
            need(enc_cap>=length and reenc_cap>=length and dec_cap==dec_peak and dec_cap>=decoded['key_bytes']+len(decoded['packed'])+10*len(decoded['palette']),'capacity accounting')
            # Include actual original section, encoded Vec and subsequent
            # decoded Vec; separate re-encode coexistence, not process RSS.
            variants.append({'encoded':frame,'decoded':decoded,'encode_capacity':enc_cap,'decode_capacity':dec_cap,'decode_peak':dec_peak,'reencode_capacity':reenc_cap})
        lean,claimed=variants;need(len(claimed['encoded'])-len(lean['encoded'])==2*len(lean['decoded']['palette']),'claim overhead')
        need(all(lean['decoded'][k]==claimed['decoded'][k]for k in ('origin','palette','mapping','indices','packed','bits','key_bytes')),'variant identity mismatch')
        need(old_peak>=old_cap and old_cap>=lean['decoded']['key_bytes']+len(lean['decoded']['packed']),'original capacity')
        out[y]={'old_cap':old_cap,'old_peak':old_peak,'variants':variants}
    need(c.pos==len(data),'trailing QA');return shared,out
