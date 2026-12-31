#!/usr/bin/env python3
"""Generate original redstone circuit probes for the pinned vanilla GameTest runner."""
import argparse, gzip, json
from pathlib import Path
from author_pack import block, compound, ints, i32, listtag
def circuit(length, repeater=None, facing=None, gap=None):
    # Shared floor, a pure straight path, zero initial wire power.
    palette=[block("minecraft:stone"),block("minecraft:air"),
        block("minecraft:test_block",{"mode":"start","facing":"east"}),
        block("minecraft:test_block",{"mode":"accept","facing":"west"}),
        block("minecraft:redstone_wire",{"east":"side","west":"side","north":"none","south":"none","power":"0"})]
    if repeater is not None:
        palette.append(block("minecraft:repeater",{"delay":"1","facing":facing,"locked":"false","powered":"false"}))
    cells=[]
    for x in range(length+2):
        for y in range(2):
            state=0 if y==0 else 2 if x==0 else 3 if x==length+1 else 5 if x==repeater else 1 if x==gap else 4
            cells.append(compound(listtag("pos",3,[i32(x),i32(y),i32(0)]),ints("state",state)))
    root=compound(ints("DataVersion",4440),listtag("size",3,[i32(length+2),i32(2),i32(1)]),
        listtag("palette",10,palette),listtag("blocks",10,cells),listtag("entities",10,[]))
    return gzip.compress(b"\x0a\x00\x00"+root,mtime=0)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("out",type=Path);a=p.parse_args()
    out=a.out;out.mkdir(parents=False,exist_ok=False)
    (out/"pack.mcmeta").write_text(json.dumps({"pack":{"pack_format":81,"description":"OpenCore authored redstone circuit probes"}},indent=2)+"\n")
    base=out/"data"/"opencore";(base/"structure").mkdir(parents=True);(base/"test_instance").mkdir()
    for name,kwargs in (("wire1",dict(length=1)),("wire15",dict(length=15)),("wire16",dict(length=16)),
        ("gap",dict(length=5,gap=3)),("repeater_east",dict(length=18,repeater=9,facing="east")),
        ("repeater_west",dict(length=18,repeater=9,facing="west"))):
        name="circuit_"+name
        (base/"structure"/(name+".nbt")).write_bytes(circuit(**kwargs))
        (base/"test_instance"/(name+".json")).write_text(json.dumps({"environment":"minecraft:default",
            "structure":"opencore:"+name,"max_ticks":40,"setup_ticks":0,"required":True,
            "type":"minecraft:block_based"},indent=2)+"\n")
if __name__=="__main__":main()
