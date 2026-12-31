#!/usr/bin/env python3
"""Source-only generic and repaired-CRC adversarial section exchange QA."""
import argparse,random,struct,subprocess,tempfile,unittest
from pathlib import Path
from codec_oracle import decode_frame,encode_frame,raw_frame,crc,MAX,HEADER,BUILTIN_FP,NO_MAPPING,key,parse_roundtrip,exact_source
from oracle import MAPPING,BUILTIN
from reference import MAX_NBT,expected
from test_typed_import import region,packed_source
from test_nbt_oracle import state,block,sec,chunk,S
BINARY=None
def text(raw):return struct.pack('>H',len(raw))+raw
def patch(frame,start,value,repair=True):
    b=bytearray(frame[:-4]);b[start:start+len(value)]=value
    return crc(b)if repair else bytes(b)+frame[-4:]
def key_length(i,n):
    # Construct exactly n canonical bytes with <=64 sorted unique printable
    # property keys and <=256-byte fields, no private or copyrighted content.
    name=f'probe:k{i:04}'.encode();remaining=n-4-len(name);count=(remaining+515)//516
    assert 0<count<=64 and remaining>=7*count
    extra=remaining-7*count;props=[]
    for j in range(count):
        more=min(extra,509);extra-=more
        k=f'p{j:02}'.encode()+b'a'*min(more,253)
        v=b'v'*max(0,more-253);props.append((k,v))
    assert extra==0
    out=key(name,props);assert len(out)==n;return out
class QA(unittest.TestCase):
    def invoke(self,raw):
        return subprocess.run([BINARY,'decode'],input=raw,capture_output=True,timeout=30)
    def accept(self,raw):
        a=decode_frame(raw);p=self.invoke(raw);self.assertEqual(p.returncode,0,p.stderr);self.assertEqual(p.stdout,raw);self.assertEqual(decode_frame(p.stdout),a);return a
    def reject(self,raw):
        p=self.invoke(raw);self.assertNotEqual(p.returncode,0);self.assertEqual(p.stdout,b'')
    def test_generic_all_builtin_unknown_and_claims(self):
        # User-supplied section need not have originated from NBT.
        keys=sorted(list(MAPPING)+[key(b'minecraft:future',[]),key(b'minecraft:stone',[(b'extra',b'1')]),
            key(b'example:air',[]),key(b'minecraft:air',[(b'a=b',b'c')]),key(b'minecraft:air',[(b'a',b'b=c')]),
            key(b'minecraft:water',[(b'level',b'8')]),key(b'example:arbitrary',[(b'k',b'')])])
        n=len(keys);indices=[i%n for i in range(4096)];origin=(-30_000_000,29_999_984,16)
        lean=encode_frame(origin,keys,indices);claimed=encode_frame(origin,keys,indices,True)
        a,b=self.accept(lean),self.accept(claimed)
        self.assertEqual(len(claimed)-len(lean),2*n)
        self.assertEqual(a['mapping'],b['mapping']);self.assertEqual(a['indices'],indices)
        self.assertEqual(sum(v!=NO_MAPPING for v in a['mapping']),115)
        self.assertEqual(a['mapping'],[MAPPING.get(k,NO_MAPPING)for k in keys])
        # Legitimate repaired-CRC identity change is NOT authentication:
        # a syntactically valid unknown remains an exact different identity.
        x=encode_frame((0,0,0),[key(b'example:a',[])],[0]*4096,True)
        y=encode_frame((0,0,0),[key(b'example:b',[])],[0]*4096,True)
        self.accept(x);self.accept(y);self.assertNotEqual(x,y)
    def test_widths_and_exact_max_cap(self):
        rng=random.Random(4388)
        for n in (1,2,3,5,9,17,33,65,129,257,513,1025,2049,4096):
            keys=sorted(key(f'probe:x{i:04}'.encode(),[])for i in range(n))
            vals=[rng.randrange(n)for _ in range(4096)]
            for claim in (False,True):
                frame=encode_frame((16,-16,32),keys,vals,claim)
                a=self.accept(frame);self.assertEqual(a['indices'],vals);self.assertEqual(len(a['packed']),512*(n-1).bit_length())
        # Exact format-wide cap: 4096 unique 2048-byte keys total 8 MiB,
        # 12-bit 6144-byte indices, claimed mapping for every entry.
        keys=[key_length(i,2048)for i in range(4096)];self.assertEqual(sum(map(len,keys)),MAX_NBT);self.assertEqual(keys,sorted(keys))
        frame=encode_frame((0,0,0),keys,list(range(4096)),True);self.assertEqual(len(frame),MAX);a=self.accept(frame);self.assertEqual(a['key_bytes'],MAX_NBT)
        self.reject(frame+b'\0')
        self.reject(patch(frame,56,struct.pack('>I',MAX_NBT+1)))
    def test_repaired_crc_hostile_frames(self):
        air=key(b'minecraft:air',[]);stone=key(b'minecraft:stone',[]);future=key(b'minecraft:future',[])
        keys=sorted((air,stone,future));vals=[i%3 for i in range(4096)]
        valid=encode_frame((0,0,0),keys,vals,True);self.accept(valid)
        for start,value in [(0,b'NOPE'),(4,b'\x02'),(5,b'\x02'),(6,b'\x03'),(7,b'\x01'),(8,b'\xff'*32),(40,struct.pack('>i',1)),(44,struct.pack('>i',30_000_000)),(48,struct.pack('>i',-30_000_016)),(52,b'\x00\x00'),(52,b'\x10\x01'),(54,b'\x00\x01'),(56,struct.pack('>I',1)),(60,struct.pack('>I',1)),(64,struct.pack('>I',0xffffffff))]:
            with self.subTest(start=start):self.reject(patch(valid,start,value))
        self.reject(patch(valid,68,b'\xff',repair=False))
        for i in (0,1,4,63,64,len(valid)-1):self.reject(valid[:i])
        self.reject(crc(valid[:-4]+b'\0'))
        self.reject(raw_frame((0,0,0),[air,air],b'\0'*512,1,True))
        self.reject(raw_frame((0,0,0),[stone,air],b'\0'*512,1,False))
        # Source local packed values > n-1 with otherwise valid length+CRC.
        lean=encode_frame((0,0,0),keys,vals)
        b=bytearray(lean[:-4]);b[-1]|=0xc0;self.reject(crc(b))
        bad_claims=[0]*len(keys)
        for raw in (0,3,115,256,65534):
            values=[MAPPING.get(k,NO_MAPPING)for k in keys];values[keys.index(future)]=raw
            self.reject(raw_frame((0,0,0),keys,decode_frame(valid)['packed'],2,True,values))
        for raw in (3,NO_MAPPING,256):
            values=[MAPPING.get(k,NO_MAPPING)for k in keys];values[keys.index(air)]=raw
            self.reject(raw_frame((0,0,0),keys,decode_frame(valid)['packed'],2,True,values))
        malformed=[
            key(b'Minecraft:air',[]),key(b'a:',[]),key(b':b',[]),key(b'a:b:c',[]),key(b'a',[]),key(b'a:\xff',[]),
            key(b'a:b',[(b'',b'v')]),key(b'a:b',[(b'k',b'\xc0\x80')]),key(b'a:b',[(b'\xff',b'v')]),key(b'a:b',[(b'k',b'\t')]),
            key(b'a:b',[(b'k',b'1'),(b'k',b'2')]),key(b'a:b',[(b'k'*257,b'v')]),key(b'a:b',[(b'k',b'v'*257)]),
            key(b'a:b',[(f'p{i:02}'.encode(),b'')for i in range(65)]),
            text(b'a:b')+b'\x00\x02'+text(b'z')+text(b'1')+text(b'a')+text(b'2'),
            key(b'a:b',[])+b'\0',b'\xff\xffx',text(b'a:b')+b'\x00\x01'+text(b'k'),
        ]
        for i,k in enumerate(malformed):
            with self.subTest(key=i):self.reject(raw_frame((0,0,0),[k],b'',0,False))
    def test_imported_duplicate_reorder_canonical_exchange(self):
        a=state(b'example:unknown',((8,b'z',S(b'v')),(8,b'a',S(b'w'))))
        dup=state(b'example:unknown',((8,b'a',S(b'w')),(8,b'z',S(b'v'))))
        b=state(b'minecraft:stone')
        cells=[i%3 for i in range(4096)]
        versions=[
            (chunk((sec(1,block((a,b,dup),packed_source(3,cells))),)),),
            (chunk((sec(1,block((b,a,dup),packed_source(3,[1 if x==0 else 0 if x==1 else 2 for x in cells]))),)),),
            (chunk((sec(1,block((a,b),packed_source(2,[0 if x==2 else x for x in cells]))),)),),
        ]
        frames=[]
        with tempfile.TemporaryDirectory()as tmp:
            path=Path(tmp)/'r.-1.0.mca'
            for (nbt,)in versions:
                path.write_bytes(region(nbt,-1,0))
                p=subprocess.run([BINARY,'roundtrip',str(path),'-1','0','-1','0'],capture_output=True,timeout=15)
                self.assertEqual(p.returncode,0,p.stderr);_,r=parse_roundtrip(p.stdout);s=r[1]
                _,refs,_,_=expected(nbt,-1,0)
                for v in s['variants']:exact_source(v['decoded'],refs[1],(-16,16,0))
                frames.append([v['encoded']for v in s['variants']])
        self.assertEqual(frames[0],frames[1]);self.assertEqual(frames[0],frames[2])
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True);a=p.parse_args();BINARY=str(Path(a.binary).resolve());unittest.main(argv=[__file__],verbosity=2)
