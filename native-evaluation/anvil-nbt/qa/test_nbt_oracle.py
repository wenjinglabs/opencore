#!/usr/bin/env python3
"""Source-only synthetic differential/mutation tests for the probe."""
import argparse,random,struct,subprocess,tempfile,unittest,zlib
from pathlib import Path
from reference import Tree,expected,parse_wire,MAX_NBT,MAX_NODES
BINARY=None
I=lambda n:struct.pack('>i',n)
S=lambda b:struct.pack('>H',len(b))+b
F=lambda t,k,p:bytes((t,))+S(k)+p
C=lambda *f:b''.join(f)+b'\0'
L=lambda t,n,p:bytes((t,))+I(n)+p
A=lambda n,p:I(n)+p
def root(*f):return b'\x0a'+S(b'\xed\xa0\xbd\xed\xb8\x80')+C(*f)
def state(name,props=(),extra=()):
    return C(F(10,b'Properties',C(*(F(t,k,v)for t,k,v in props))),*extra,F(8,b'Name',S(name)))
def words(n,rng,padding=True):
    bits=max(4,(n-1).bit_length());per=64//bits;vals=[rng.randrange(n)for _ in range(4096)];out=[]
    for i in range(0,4096,per):
        seq=vals[i:i+per];w=sum(v<<(bits*j)for j,v in enumerate(seq));used=len(seq)*bits
        if padding:w|=((1<<(64-used))-1)<<used
        out.append(struct.pack('>Q',w))
    return b''.join(out)
def block(entries,raw=None,extra=()):
    data=()if raw is None else (F(12,b'data',A(len(raw)//8,raw)),)
    return C(*data,*extra,F(9,b'palette',L(10,len(entries),b''.join(entries))))
def sec(y,bs=None,extra=()):
    fields=()if bs is None else (F(10,b'block_states',bs),)
    return C(*fields,*extra,F(1,b'Y',struct.pack('>b',y)))
def chunk(secs=(),extra=(),x=-1,z=0,extra_root=()):
    return root(*extra,F(9,b'sections',L(10,len(secs),b''.join(secs))),F(3,b'DataVersion',I(4440)),F(3,b'xPos',I(x)),*extra_root,F(3,b'zPos',I(z)))
def region(nbt,codec=2):
    body=zlib.compress(nbt)if codec==2 else nbt;record=I(len(body)+1)+bytes((codec,))+body
    sectors=(len(record)+4095)//4096;assert 1<=sectors<=255
    hdr=bytearray(8192);struct.pack_into('>I',hdr,31*4,2<<8|sectors)
    return bytes(hdr)+record.ljust(sectors*4096,b'\0')

class QA(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.path=Path(self.temp.name)/'r.-1.0.mca'
    def tearDown(self):self.temp.cleanup()
    def invoke(self,nbt,mode='metadata',codec=2,cx=-1):
        self.path.write_bytes(region(nbt,codec))
        return subprocess.run([BINARY,mode,str(self.path),'-1','0',str(cx),'0'],capture_output=True,timeout=10)
    def accept(self,nbt,codec=2):
        wire,sections,version,nodes=expected(nbt,-1,0);p=self.invoke(nbt,codec=codec);self.assertEqual(p.returncode,0,p.stderr);self.assertEqual(p.stdout,wire);self.assertEqual(parse_wire(p.stdout),(-1,0,version,sections))
        q=self.invoke(nbt,'framing',codec=codec);self.assertEqual(q.returncode,0,q.stderr);self.assertEqual(int(q.stdout),nodes)
    def reject(self,nbt,mode='metadata',codec=2):
        p=self.invoke(nbt,mode,codec=codec);self.assertNotEqual(p.returncode,0);self.assertEqual(p.stdout,b'')
    def test_all_tags_modified_utf_and_empty_list_types(self):
        # Raw Java modified UTF-8 NUL and supplementary surrogate pair. Also
        # raw invalid bytes in ignored strings: parser is framing not MUTF validator.
        values=[(1,b'\xff'),(2,b'\xff'*2),(3,b'\xff'*4),(4,b'\xff'*8),(5,b'\x7f\xc0\x00\x00'),(6,b'\xff'*8),
            (7,A(4,b'\x00\xff\x7f\x80')),(8,S(b'\xc0\x80\xed\xa0\xbd\xed\xb8\x80\xff')),(9,L(9,2,L(0,0,b'')+L(8,2,S(b'\xc0\x80')+S(b'\xff')))),(10,C(F(8,b'\xff',S(b'')))),(11,A(2,b'\x01'*8)),(12,A(2,b'\x03'*16))]
        opaque=tuple(F(t,b'\xff\xc0\x80'+bytes((t,)),v)for t,v in values)+tuple(F(9,b'empty'+bytes((t,)),L(t,0,b''))for t in range(13))
        entries=[state(b'example:a',((8,b'z',S(b'1')),(8,b'a',S(b'0'))),opaque)]
        self.accept(chunk((sec(-128,None,opaque),sec(127,block(entries,b'',opaque))),opaque),3)
    def test_widths_exact_and_property_order(self):
        rng=random.Random(9261)
        for n in (1,2,3,16,17,32,33,64,65,128,129,256,257,512,513,1024,1025,2048,2049,4096):
            entries=[state(f'probe:test/{i}'.encode(),((8,b'z',S(b'unknown-v')),(8,b'a',S(str(i).encode()))))for i in range(n)]
            self.accept(chunk((sec(0,block(entries,words(n,rng))),)))
        self.accept(chunk((sec(-1,block((state(b'example:a'),),None)),sec(0,block((state(b'example:a'),),b'')))))
    def test_structural_bounds(self):
        nested=lambda n:root(F(10,b'n',F(10,b'n',b'')*0+b''.join(b'\x0a\x00\x00'for _ in range(n-1))+b'\0'*n))
        for n in (64,):
            v=nested(n);p=self.invoke(v,'framing');self.assertEqual(p.returncode,0);self.assertEqual(int(p.stdout),n+1)
        self.reject(nested(65),'framing')
        for n,ok in ((MAX_NODES-2,True),(MAX_NODES-1,False)):
            v=root(F(9,b'n',L(1,n,b'\0'*n)));p=self.invoke(v,'framing');self.assertEqual(p.returncode==0,ok)
        v=root(F(7,b'big',A(0,b'')));n=MAX_NBT-len(v)
        v=root(F(7,b'big',A(n,b'\0'*n)));self.assertEqual(len(v),MAX_NBT)
        self.assertEqual(self.invoke(v,'framing').returncode,0);self.reject(v+b'\0','framing')
        for t,body in ((7,I(-1)),(11,I(-1)),(12,I(-1)),(9,L(0,1,b'')),(9,L(13,0,b'')),(9,L(255,0,b'')),(9,L(10,-1,b'')),(9,L(1,2147483647,b'')),(11,I(2147483647)),(12,I(2147483647)),(13,b'')):
            self.reject(root(F(t,b'bad',body)),'framing')
    def test_mutations_and_fail_closed(self):
        a=state(b'example:a');b=state(b'example:b')
        valid=chunk((sec(0,block((a,b),b'\0'*2048)),));self.accept(valid)
        # Truncate diverse tag/payload/terminator positions; private pipe stays empty.
        small=chunk((sec(-1,block((a,))),),extra=(F(8,b'raw',S(b'\xc0\x80')),))
        for i in range(len(small)):
            if i==0:continue # inflater rejects a record of no bytes; tested separately
            self.reject(small[:i])
        self.reject(small+b'\0')
        cases=[
          chunk((sec(0,None),sec(0,None))),chunk((C(),)),chunk((C(F(3,b'Y',I(0))),)),
          chunk((sec(0,None,(F(1,b'Y',b'\0'),)),)),
          chunk((sec(0,block((a,)),(F(10,b'block_states',block((a,))),)),)),
          chunk((sec(0,block(())),)),chunk((sec(0,block((a,b))),)),chunk((sec(0,block((a,b),b'\0'*8)),)),
          chunk((sec(0,block((a,b),b'\0'*2040+struct.pack('>Q',2<<60))),)),
          chunk((sec(0,block((a,),b'\0'*2040+struct.pack('>Q',1<<60))),)),
          chunk((sec(0,block((state(b'EXAMPLE:a'),))),)),
          chunk((sec(0,block((state(b'a:'),))),)),chunk((sec(0,block((state(b'a:b:c'),))),)),
          chunk((sec(0,block((state(b'a:b',((8,b'\xc0\x80',S(b'1')),)),))),)),
          chunk((sec(0,block((state(b'a:b',((8,b'v',S(b'\xc0\x80')),)),))),)),
          chunk((sec(0,block((state(b'a:b',((8,b'v',S(b'1')),(8,b'v',S(b'2')))),))),)),
          chunk((sec(0,block((state(b'a:b',tuple((8,str(i).encode(),S(b'1'))for i in range(65))),))),)),
          chunk((sec(0,block((C(),))),)),chunk((sec(0,block((C(F(8,b'Name',S(b'a:b')),F(8,b'Name',S(b'a:b'))),))),)),
          chunk((sec(0,block((a,),extra=(F(9,b'palette',L(10,1,a)),))),)),
          chunk((sec(0,block((a,),b'',(F(12,b'data',I(0)),))),)),
          chunk((),extra_root=(F(3,b'xPos',I(-1)),)),chunk((),extra_root=(F(3,b'DataVersion',I(4440)),)),
          chunk((),extra_root=(F(9,b'sections',L(10,0,b'')),)),chunk((),x=-2),
          chunk(tuple(sec(i,None)for i in range(-128,1))),
          chunk((sec(0,block((a,)*4097,b'\0'*32768)),)),root(F(3,b'xPos',I(-1)),F(9,b'sections',L(10,0,b''))),
        ]
        for i,bad in enumerate(cases):
            with self.subTest(case=i):self.reject(bad)
        self.accept(chunk(tuple(sec(i,None)for i in range(-128,0))))
        self.accept(chunk((sec(0,block((state(b'a:b',tuple((8,str(i).encode(),S(b'1'))for i in range(64))),))),)))
        p=self.invoke(valid,cx=-2);self.assertNotEqual(p.returncode,0);self.assertFalse(p.stdout)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True);a=p.parse_args();BINARY=str(Path(a.binary).resolve());unittest.main(argv=[__file__],verbosity=2)
