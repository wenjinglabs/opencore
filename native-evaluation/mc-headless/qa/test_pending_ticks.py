"""Authored minimal selected NBT block_tick visitor tests, not actual server."""
import struct,sys,unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent.parent))
from pending_block_tick_fixture import ticks
from anvil_probe import ProbeError
def s(v):return struct.pack(">H",len(v))+v
def tag(t,name,data):return bytes((t,))+s(name)+data
def i(name,v):return tag(3,name,struct.pack(">i",v))
def text(name,v):return tag(8,name,s(v))
def record(x=8,y=200,z=8,t=1,p=0,ident=b"minecraft:observer",extra=b""):
    return text(b"i",ident)+i(b"x",x)+i(b"y",y)+i(b"z",z)+i(b"t",t)+i(b"p",p)+extra+b"\0"
def root(records,*,cx=0,cz=0,typ=10,count=None,extra=b""):
    data=bytes((typ,))+struct.pack(">i",len(records)if count is None else count)+b"".join(records)
    return b"\x0a\0\0"+i(b"xPos",cx)+i(b"zPos",cz)+tag(9,b"block_ticks",data)+extra+b"\0"
class PendingTicks(unittest.TestCase):
    def test_exact(self):
        self.assertEqual(ticks(root([record()]),0,0),[("minecraft:observer",8,200,8,0,1)])
        self.assertEqual(ticks(root([],typ=0),0,0),[])
        self.assertEqual(ticks(root([],typ=10),0,0),[])
        self.assertEqual(ticks(root([record(x=-1,z=-16,t=-1,p=-3)],cx=-1,cz=-1),-1,-1),[("minecraft:observer",-1,200,-16,-3,-1)])
    def test_bad(self):
        a=root([record()])
        for b in [a[:-1],a+b"\0",root([record(x=16)]),root([record(z=-1)]),root([record(ident=b"bad id")]),
                  root([record(ident=b"\xff")]),root([record(extra=i(b"x",8))]),root([record(extra=i(b"foreign",1))]),
                  root([record(),record()]),root([],count=-1),root([],count=4097),root([],typ=3),
                  root([record()],extra=i(b"xPos",0)),root([record()],extra=tag(9,b"block_ticks",b"\0\0\0\0\0")),
                  root([record()],cx=1),root([record().replace(i(b"p",0),text(b"p",b"bad"))])]:
            with self.subTest(length=len(b)),self.assertRaises(ProbeError):ticks(b,0,0)
if __name__=="__main__":unittest.main()
