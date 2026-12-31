"""Independent QA-only generic NBT tree decoder and canonical private frame.
No production use: the Python oracle intentionally materializes small actual
records (and bounded synthetic ones), unlike the borrowed Rust visitor.
"""
import struct,re
from collections import Counter
MAX_NBT=8*1024*1024
MAX_NODES=200_000
MAX_DEPTH=64
FIXED={1:1,2:2,3:4,4:8,5:4,6:8}
ID=re.compile(rb"[a-z0-9_.-]+:[a-z0-9/._-]+\Z")
def need(x,msg):
    if not x:raise ValueError(msg)
class Tree:
    def __init__(self,data):
        need(len(data)<=MAX_NBT,'size');self.data=memoryview(data);self.p=0;self.nodes=0
    def take(self,n):
        need(0<=n<=len(self.data)-self.p,'truncated');p=self.p;self.p+=n;return bytes(self.data[p:self.p])
    def unpack(self,f):return struct.unpack(f,self.take(struct.calcsize(f)))[0]
    def byte(self):return self.unpack('>B')
    def text(self):return self.take(self.unpack('>H'))
    def length(self):
        n=self.unpack('>i');need(n>=0,'negative length');return n
    def charge(self,depth,n=1):
        self.nodes+=n;need(depth<=MAX_DEPTH and self.nodes<=MAX_NODES,'structure budget')
    def value(self,t,depth):
        self.charge(depth)
        if t in FIXED:return self.take(FIXED[t])
        if t in (7,11,12):return self.take(self.length()*{7:1,11:4,12:8}[t])
        if t==8:return self.text()
        if t==9:
            tag=self.byte();n=self.length();need(0<=tag<=12 and (tag!=0 or n==0),'bad list')
            if n and tag in FIXED:
                self.charge(depth+1,n);return tag,self.take(n*FIXED[tag])
            need(n<=MAX_NODES-self.nodes and n<=len(self.data)-self.p,'list budget')
            return tag,[self.value(tag,depth+1)for _ in range(n)]
        if t==10:
            children=[]
            while True:
                tag=self.byte()
                if tag==0:return children
                need(1<=tag<=12,'tag');name=self.text();children.append((name,tag,self.value(tag,depth+1)))
        raise ValueError('tag')
    def parse(self):
        need(self.byte()==10,'root');self.text();out=self.value(10,0);need(self.p==len(self.data),'trailing');return out
def take_field(comp,key,tag,required=True):
    hits=[(t,v)for k,t,v in comp if k==key]
    if not hits:
        need(not required,'missing field');return None
    need(len(hits)==1 and hits[0][0]==tag,'repeated/wrong field');return hits[0][1]
def text(b):return struct.pack('>H',len(b))+b
def flag(v):return bytes((v is not None,))
def valid_ascii(v,nonempty=False):return (not nonempty or len(v)>0)and len(v)<=256 and all(32<=b<=126 for b in v)

def palette_frame(entries):
    need(entries[0]==10 and 1<=len(entries[1])<=4096,'palette size/type')
    n=len(entries[1]);out=bytearray(struct.pack('>H',n))
    for comp in entries[1]:
        name=take_field(comp,b'Name',8);need(len(name)<=256 and ID.fullmatch(name) is not None,'bad resource')
        props=take_field(comp,b'Properties',10,False)or []
        need(len(props)<=64 and len({p[0]for p in props})==len(props),'prop count/duplicate')
        out+=text(name)+struct.pack('>H',len(props))
        for key,t,v in sorted(props):
            need(t==8 and valid_ascii(key,True)and valid_ascii(v),'property')
            out+=text(key)+text(v)
    return n,bytes(out)

def expected(data,cx,cz):
    cursor=Tree(data);root=cursor.parse()
    x,z=[struct.unpack('>i',take_field(root,k,3))[0]for k in(b'xPos',b'zPos')]
    need((x,z)==(cx,cz),'coordinate')
    v=take_field(root,b'DataVersion',3,False);version=struct.unpack('>i',v)[0]if v is not None else None
    sections_type,sections=take_field(root,b'sections',9)
    need((sections_type==10 or sections_type==0 and not sections)and len(sections)<=128,'sections')
    out=bytearray(b'NBF1'+struct.pack('>ii',x,z)+flag(v)+(v or b'')+struct.pack('>H',len(sections)))
    sections_ref={};nodes=cursor.nodes
    for sec in sections:
        y=struct.unpack('>b',take_field(sec,b'Y',1))[0];need(y not in sections_ref,'duplicate Y')
        bs=take_field(sec,b'block_states',10,False);out+=struct.pack('>b',y)+flag(bs)
        if bs is None:sections_ref[y]=None;continue
        n,frame=palette_frame(take_field(bs,b'palette',9));words=take_field(bs,b'data',12,False)
        bit=max(4,(n-1).bit_length());per=64//bit;mask=(1<<bit)-1
        if n!=1 or words:
            need(words is not None and len(words)==8*((4096+per-1)//per),'wrong longs')
            packed=struct.unpack('>'+str(len(words)//8)+'Q',words)
            need(all((packed[i//per]>>(bit*(i%per)))&mask<n for i in range(4096)),'bad index')
        out+=frame+flag(words)
        if words is not None:out+=struct.pack('>I',len(words))+words
        sections_ref[y]=(n,frame,words)
    return bytes(out),sections_ref,version,nodes

def parse_wire(data):
    c=Tree(data);need(c.take(4)==b'NBF1','magic')
    x,z=c.unpack('>i'),c.unpack('>i')
    def present():
        n=c.byte();need(n in (0,1),'flag');return n==1
    v=c.unpack('>i')if present()else None
    n=c.unpack('>H');need(n<=128,'sections');sections={}
    for _ in range(n):
        y=c.unpack('>b');need(y not in sections,'duplicate Y')
        if not present():sections[y]=None;continue
        start=c.p;n=c.unpack('>H');need(1<=n<=4096,'palette length')
        for _ in range(n):
            c.text();p=c.unpack('>H');need(p<=64,'props')
            for _ in range(p):c.text();c.text()
        palette=bytes(c.data[start:c.p]);words=None
        if present():
            count=c.unpack('>I');need(count<=4096*8 and count%8==0,'words');words=c.take(count)
        sections[y]=(n,palette,words)
    need(c.p==len(data),'trailing frame')
    return x,z,v,sections
