#!/usr/bin/env python3
"""Local-only adapter: print aggregate checks, never write/export real cells."""
import argparse
import json
import subprocess
from pathlib import Path

p=argparse.ArgumentParser(description=__doc__)
p.add_argument("--section",required=True,type=Path)
p.add_argument("--mesh-bin",required=True,type=Path)
a=p.parse_args()
if a.section.stat().st_size>2*1024*1024:
    raise SystemExit("section input too large")
x=json.loads(a.section.read_text())
if x.get("schema_version")!=1 or x.get("dimensions")!=[16,16,16] or x.get("order")!="x-fastest,z-next,y-last" or x.get("properties_preserved") is not True:
    raise SystemExit("unsupported section schema")
origin=x.get("origin")
if not isinstance(origin,list) or len(origin)!=3 or any(type(v)!=int or v%16 or abs(v)>30_000_000 for v in origin):
    raise SystemExit("invalid origin")
palette=x.get("palette")
states=x.get("states")
if not isinstance(palette,list) or not 1<=len(palette)<=4096 or not isinstance(states,list) or len(states)!=4096:
    raise SystemExit("invalid section length")
lines=[]
for entry in palette:
    if not isinstance(entry,dict) or set(entry)!={"id","properties"} or not isinstance(entry["id"],str) or not isinstance(entry["properties"],dict):
        raise SystemExit("invalid palette")
    props=entry["properties"]
    if not all(isinstance(k,str) and isinstance(v,str) and k and v for k,v in props.items()):
        raise SystemExit("invalid property")
    fields=[entry["id"]]+[k+"="+props[k] for k in sorted(props)]
    if any(any(c in f for c in "\t\r\n") for f in fields):
        raise SystemExit("invalid palette text")
    line="\t".join(fields)
    if len(line.encode("utf8"))>512:
        raise SystemExit("palette value too long")
    lines.append(line)
if any(type(s)!=int or not 0<=s<len(lines) for s in states):
    raise SystemExit("invalid palette index")
text="MCSR1\t"+"\t".join(map(str,origin))+"\n"+"\n".join(lines[s] for s in states)+"\n"
r=subprocess.run([str(a.mesh_bin.resolve())],input=text,text=True,capture_output=True,timeout=10)
if r.returncode:
    raise SystemExit("local typed mesh rejected input")
result=json.loads(r.stdout)
if result.get("status")!="pass":
    raise SystemExit("local typed mesh oracle failed")
print(json.dumps(result,sort_keys=True))
