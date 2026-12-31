#!/usr/bin/env python3
"""Source-only synthetic exact import, mismatch and storage-bound tests."""
import argparse,copy,random,struct,subprocess,tempfile,unittest,zlib
from pathlib import Path
from oracle import expected,parse_wire,validate_section,MAPPING,BUILTIN,NO_MAPPING
from test_nbt_oracle import state,block,sec,chunk,root,F,C,L,I,S,words
BINARY=None
def packed_source(n,cells):
    bits=max(4,(n-1).bit_length());per=64//bits
    return b''.join(struct.pack('>Q',sum(v<<(j*bits)for j,v in enumerate(cells[i:i+per])))for i in range(0,4096,per))
def region(nbt,cx,cz):
    payload=zlib.compress(nbt);rec=I(len(payload)+1)+b'\x02'+payload;sectors=(len(rec)+4095)//4096
    assert 1<=sectors<=255;header=bytearray(8192);slot=cx%32+32*(cz%32)
    struct.pack_into('>I',header,slot*4,(2<<8)|sectors);return bytes(header)+rec.ljust(sectors*4096,b'\0')
class QA(unittest.TestCase):
    def setUp(self):self.tmp=tempfile.TemporaryDirectory()
    def tearDown(self):self.tmp.cleanup()
    def invoke(self,nbt,cx=-1,cz=0):
        rx,rz=cx//32,cz//32;path=Path(self.tmp.name)/f'r.{rx}.{rz}.mca';path.write_bytes(region(nbt,cx,cz))
        return subprocess.run([BINARY,str(path),str(rx),str(rz),str(cx),str(cz)],capture_output=True,timeout=15)
    def accept(self,nbt,cx=-1,cz=0):
        _,sections,_,_=expected(nbt,cx,cz);p=self.invoke(nbt,cx,cz);self.assertEqual(p.returncode,0,p.stderr)
        _,got=parse_wire(p.stdout);self.assertEqual(set(got),set(sections))
        for y,v in sections.items():
            if v is None:self.assertIsNone(got[y])
            else:validate_section(got[y],v,(cx*16,y*16,cz*16))
        return got
    def reject(self,nbt,cx=-1,cz=0):
        p=self.invoke(nbt,cx,cz);self.assertNotEqual(p.returncode,0);self.assertEqual(p.stdout,b'')
    def test_exact_builtin_and_unknown(self):
        entries=[]
        for line in BUILTIN['lines']:
            name,*p=line.encode().split(b'\t')
            entries.append(state(name,tuple((8,k,S(v))for k,v in (x.split(b'=',1)for x in p))))
        unknown=[state(b'minecraft:stone',((8,b'extra',S(b'1')),)),state(b'minecraft:water',((8,b'level',S(b'8')),)),state(b'minecraft:grass_block'),state(b'minecraft:redstone_wire',((8,b'east',S(b'up')),)),state(b'minecraft:new_block'),state(b'example:stone'),state(b'example:air'),state(b'minecraft:air',((8,b'a=b',S(b'c')),)),state(b'minecraft:air',((8,b'a',S(b'b=c')),)),state(b'minecraft:oak_log',((8,b'axis',S(b'X')),))]
        entries+=unknown;n=len(entries);cells=[i%n for i in range(4096)]
        data=chunk((sec(-4,block(entries,packed_source(n,cells))),))
        got=self.accept(data)[-4];self.assertEqual(got['coverage'][2:],[115,len(unknown)] if isinstance(got['coverage'],list)else (115,len(unknown)))
        self.assertEqual(set(x for x in got['mapping']if x!=NO_MAPPING),set(range(115)))
        # A corrupted support mapping/fingerprint or local bitstream is not
        # accepted merely because it has the right palette cardinality.
        _,ref,_,_=expected(data,-1,0)
        for mutation in ('mapping','fingerprint','indices'):
            bad=copy.deepcopy(got)
            if mutation=='mapping':bad['mapping'][bad['mapping'].index(NO_MAPPING)]=0
            elif mutation=='fingerprint':bad['fp']=b'\0'*32
            else:bad['packed']=bytes((bad['packed'][0]^1,))+bad['packed'][1:]
            with self.assertRaises(ValueError):validate_section(bad,ref[-4],(-16,-64,0))
    def test_dedup_determinism_and_unused(self):
        a=state(b'example:a',((8,b'z',S(b'v')),(8,b'a',S(b'w'))))
        dup=state(b'example:a',((8,b'a',S(b'w')),(8,b'z',S(b'v'))))
        b=state(b'minecraft:stone');unused=state(b'minecraft:unsupported')
        original=[a,b,dup,unused];cells=[i%3 for i in range(4096)]
        q=self.accept(chunk((sec(1,block(original,packed_source(4,cells))),)))[1]
        shuffled=[unused,dup,b,a];new=[{0:3,1:2,2:1}[i]for i in cells]
        alt=self.accept(chunk((sec(1,block(shuffled,packed_source(4,new))),)))[1]
        self.assertEqual(q['palette'],alt['palette']);self.assertEqual(q['packed'],alt['packed'])
        self.assertEqual(q['fp'],alt['fp']);self.assertEqual(q['section_fp'],alt['section_fp'])
        without=[a,b,unused];collapsed=[0 if i==2 else i for i in cells]
        smaller=self.accept(chunk((sec(1,block(without,packed_source(3,collapsed))),)))[1]
        self.assertEqual(q['section_fp'],smaller['section_fp'])
        self.assertEqual(q['source_n'],4);self.assertEqual(len(q['palette']),3)
        self.assertEqual(q['memory'][0],q['memory'][1])
        moved=self.accept(chunk((sec(2,block(original,packed_source(4,cells))),)))[2]
        self.assertEqual(q['fp'],moved['fp']);self.assertNotEqual(q['section_fp'],moved['section_fp'])
    def test_all_index_widths_and_capacity(self):
        rng=random.Random(7441)
        for n in (1,2,3,5,9,17,33,65,129,257,513,1025,2049,4096):
            entries=[state(f'example:typed_{i:04}'.encode())for i in range(n)]
            data=chunk((sec(0,block(entries,words(n,rng))),))
            s=self.accept(data)[0]
            self.assertEqual(s['bits'],(n-1).bit_length())
            self.assertEqual(s['memory'][3],512*s['bits'])
            self.assertEqual(s['coverage'],(0,4096,0,n))
        many=state(b'example:duplicate',tuple((8,f'p{i:02}'.encode(),S(b'x'*256))for i in range(64)))
        entries=[many]*16
        q=self.accept(chunk((sec(0,block(entries,words(16,rng))),)))[0]
        self.assertEqual((q['bits'],q['memory'][3],q['memory'][4]),(0,0,0));self.assertEqual(q['memory'][0],q['memory'][1]);self.assertEqual(len(q['palette']),1)
        # Missing block_states stays absent, not fabricated air; 128-section bound.
        q=self.accept(chunk(tuple(sec(y,None)for y in range(-128,0))));self.assertEqual(len(q),128);self.assertTrue(all(v is None for v in q.values()))
    def test_bounds_and_fail_closed(self):
        a=state(b'minecraft:air');b=state(b'example:other')
        c=chunk((sec(0,block((a,b),b'\0'*2048)),))
        for i in (1,2,3,7,len(c)//2,len(c)-1):self.reject(c[:i])
        self.reject(c+b'\0')
        self.reject(chunk((sec(0,block((a,b),None)),)))
        self.reject(chunk((sec(0,block((a,b),b'\0'*2040+struct.pack('>Q',2<<60))),)))
        self.reject(chunk((sec(0,None),sec(0,None))))
        self.reject(chunk((sec(0,block((state(b'example:a',((8,b'x',S(b'1')),(8,b'x',S(b'2')))),))),)))
        self.reject(chunk((sec(0,block((state(b'example:a',((8,b'x',S(b'\xc0\x80')),)),))),)))
        self.reject(chunk((sec(0,block((state(b'EXAMPLE:bad'),))),)))
        self.reject(chunk((sec(0,block((a,))),),x=-2))
        for cx,cz in ((1_875_000,0),(-1_875_001,0),(2_147_483_647,0),(-2_147_483_648,0),(0,1_875_000)):
            self.reject(chunk((sec(0,block((a,))),),x=cx,z=cz),cx,cz)
        for cx,cz in ((-1_875_000,1_874_999),(1_874_999,-1_875_000)):
            self.accept(chunk((sec(-128,block((a,))),),x=cx,z=cz),cx,cz)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True);a=p.parse_args();BINARY=str(Path(a.binary).resolve());unittest.main(argv=[__file__],verbosity=2)
