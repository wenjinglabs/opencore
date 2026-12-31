#!/usr/bin/env python3
"""Write original tiny authored vanilla block-based GameTest synthetic pack.
No external code/assets/structures. Output folder must be new; vanilla fixture only."""
import argparse,gzip,json,struct
from pathlib import Path
def u16(n):return struct.pack(">H",n)
def i32(n):return struct.pack(">i",n)
def st(s):
    x=s.encode("ascii");return u16(len(x))+x
def named(t,key,value):return bytes([t])+st(key)+value
def compound(*parts):return b"".join(parts)+b"\0"
def strings(key,s):return named(8,key,st(s))
def ints(key,n):return named(3,key,i32(n))
def listtag(key,t,parts):
    return named(9,key,bytes([t])+i32(len(parts))+b"".join(parts))
def block(name,props=None):
    return compound(strings("Name",name),named(10,"Properties",compound(*(strings(k,v)for k,v in sorted((props or {}).items())))) if props else b"")
def structure(connect):
    palette=[block("minecraft:test_block",{"mode":"start","facing":"east"}),
             block("minecraft:test_block",{"mode":"accept","facing":"west"}),
             block("minecraft:air")]
    cells=[]
    for x in range(3):
        state=0 if x==0 else 1 if x==(1 if connect else 2) else 2
        cells.append(compound(listtag("pos",3,[i32(x),i32(0),i32(0)]),ints("state",state)))
    root=compound(ints("DataVersion",4440),listtag("size",3,[i32(3),i32(1),i32(1)]),
                  listtag("palette",10,palette),listtag("blocks",10,cells),listtag("entities",10,[]))
    return gzip.compress(b"\x0a\x00\x00"+root,mtime=0)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("out",type=Path);a=p.parse_args()
    out=a.out;out.mkdir(parents=False,exist_ok=False)
    (out/"pack.mcmeta").write_text(json.dumps({"pack":{"pack_format":81,"description":"OpenCore authored positive/negative block test"}},indent=2)+"\n")
    base=out/"data"/"opencore";(base/"structure").mkdir(parents=True);(base/"test_instance").mkdir()
    for name,connect in (("adjacent_accept",True),("disconnected_control",False)):
        (base/"structure"/(name+".nbt")).write_bytes(structure(connect))
        (base/"test_instance"/(name+".json")).write_text(json.dumps({"environment":"minecraft:default","structure":"opencore:"+name,"max_ticks":20,"setup_ticks":0,"required":True,"type":"minecraft:block_based"},indent=2)+"\n")
if __name__=="__main__":main()
