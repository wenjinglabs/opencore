#!/usr/bin/env python3
"""Independent exact layout/properties check of one explicit Anvil fixture section.
Input is a locally saved section from anvil_probe; prints only fixed-fixture counts.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from mc_server import TYPED_SECTION_ORIGIN,TYPED_STATES

def need(ok,message):
    if not ok:raise ValueError(message)

def parse(s):
    if "[" not in s:return s,()
    base,props=s.split("[",1)
    need(props.endswith("]"),"invalid expected state")
    pairs=[tuple(x.split("=",1)) for x in props[:-1].split(",")]
    return base,tuple(sorted(pairs))

def pairs(xs):
    d={}
    for k,v in xs:
        need(k not in d,"duplicate JSON field");d[k]=v
    return d

def validate(obj):
    need(type(obj)is dict and set(obj)=={"schema_version","origin","dimensions","order","palette","states","properties_preserved"},"section_fields")
    need(type(obj["schema_version"]) is int and obj["schema_version"]==1 and obj["origin"]==list(TYPED_SECTION_ORIGIN) and obj["dimensions"]==[16]*3 and obj["order"]=="x-fastest,z-next,y-last" and obj["properties_preserved"] is True,"section_header")
    pal=[]
    need(type(obj["palette"])is list and 1<=len(obj["palette"])<=4096,"palette_length")
    for row in obj["palette"]:
        need(type(row)is dict and set(row)=={"id","properties"} and type(row["id"])is str and type(row["properties"]) is dict,"palette_entry")
        need(all(type(k)is str and type(v)is str for k,v in row["properties"].items()),"nonstring_property")
        pal.append((row["id"],tuple(sorted(row["properties"].items()))))
    states=obj["states"]
    need(type(states)is list and len(states)==4096 and all(type(i)is int and 0<=i<len(pal) for i in states),"state_indices")
    expected=dict((tuple(p),parse(b)) for p,b in TYPED_STATES)
    need(len(expected)==21,"fixture_length")
    seen=Counter()
    ox,oy,oz=TYPED_SECTION_ORIGIN
    for i,idx in enumerate(states):
        position=(ox+(i%16),oy+(i//256),oz+(i//16)%16)
        want=expected.get(position,("minecraft:air",()))
        got=pal[idx]
        need(got==want,"section state mismatch at fixed-fixture position "+str(position))
        seen[got]+=1
    counts=[]
    for (name,prop),count in sorted(seen.items()):
        counts.append({"id":name,"properties":dict(prop),"count":count})
    return {"status":"fixture_exact","origin":list(TYPED_SECTION_ORIGIN),"non_air_positions":len(expected),
            "all_cells_verified":len(states),"distinct_states":len(counts),"state_counts":counts}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("section",type=Path);a=p.parse_args()
    try:
        with a.section.open("rb") as f:b=f.read(512*1024+1)
        need(len(b)<=512*1024,"section_oversize")
        r=validate(json.loads(b.decode("utf-8"),object_pairs_hook=pairs))
    except (OSError,ValueError,UnicodeError,RecursionError) as e:
        print(json.dumps({"status":"failed","error":str(e)[:160]},ensure_ascii=False));return 1
    print(json.dumps(r,ensure_ascii=False,indent=2));return 0
if __name__=="__main__":raise SystemExit(main())
