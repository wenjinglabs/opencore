#!/usr/bin/env python3
"""Bounded, explicit projection of a PRIVATE Anvil section into our Rust IDs."""
import argparse, collections, json, pathlib, re, subprocess
MAX_BYTES=2*1024*1024
CELLS=4096
AIR={"minecraft:air","minecraft:cave_air","minecraft:void_air"}
SUPPORTED=AIR|{"minecraft:grass_block","minecraft:dirt","minecraft:stone","minecraft:sand","minecraft:oak_log","minecraft:oak_leaves"}
KNOWN_NON_AIR=(SUPPORTED-AIR)|{"minecraft:emerald_block"}
class Invalid(ValueError):pass
def check(v,label):
    if not v:raise Invalid(label)
def no_dups(pairs):
    d={}
    for k,v in pairs:
        check(k not in d,"duplicate JSON field");d[k]=v
    return d
def exact(v,keys,label):
    check(type(v) is dict and set(v)==set(keys.split()),label)
def integer(v,lo,hi):
    return type(v) is int and lo<=v<=hi
def read_section(path):
    with path.open("rb") as f:raw=f.read(MAX_BYTES+1)
    check(0<len(raw)<=MAX_BYTES,"input size")
    try:obj=json.loads(raw,object_pairs_hook=no_dups,parse_constant=lambda _: (_ for _ in ()).throw(Invalid("nonfinite")))
    except (ValueError,UnicodeError,RecursionError) as e:raise Invalid("invalid JSON") from e
    return validate(obj)
def validate(s):
    exact(s,"schema_version origin dimensions order palette states properties_preserved","section fields")
    check(type(s["schema_version"]) is int and s["schema_version"]==1 and s["properties_preserved"] is True,"schema")
    check(type(s["dimensions"]) is list and len(s["dimensions"])==3 and all(type(x) is int and x==16 for x in s["dimensions"]),"section dimensions")
    check(s["order"]=="x-fastest,z-next,y-last","section order")
    p=s["origin"];check(type(p) is list and len(p)==3 and all(integer(x,-30000000,30000000) and x%16==0 for x in p),"section origin")
    palette=s["palette"];check(type(palette) is list and 1<=len(palette)<=CELLS,"palette size")
    for entry in palette:
        exact(entry,"id properties","palette entry")
        check(type(entry["id"]) is str and len(entry["id"])<=128 and re.fullmatch(r"[a-z0-9_.-]+:[a-z0-9_./-]+",entry["id"]) is not None,"block ID")
        props=entry["properties"];check(type(props) is dict and len(props)<=64,"properties")
        check(all(type(k) is str and 0<len(k)<=64 and re.fullmatch(r"[a-z0-9_]+",k) and type(v) is str and 0<len(v)<=128 and re.fullmatch(r"[a-z0-9_.+/-]+",v) for k,v in props.items()),"property value")
    states=s["states"];check(type(states) is list and len(states)==CELLS and all(integer(i,0,len(palette)-1) for i in states),"state indexes")
    return s
def analyze(s, allow_id_only=False):
    palette=s["palette"];states=s["states"];used=collections.Counter(states)
    names=collections.Counter();prop_count=0
    for idx,count in used.items():
        p=palette[idx];names[p["id"]]+=count
        if p["properties"]:prop_count+=count
    unsupported={n:c for n,c in sorted(names.items()) if n not in SUPPORTED}
    unclassified={n:c for n,c in sorted(names.items()) if n not in AIR|KNOWN_NON_AIR}
    occupancy={"scope":"known_id_air_non_air_classification_only_not_collision_or_mesh",
               "air_cells":sum(names[n] for n in AIR),"known_non_air_cells":sum(names[n] for n in KNOWN_NON_AIR),
               "unclassified_ids":unclassified,"complete":not unclassified}
    r={"schema_version":1,"status":"rejected","scope":"section_ID_projection_not_gameplay_parity",
       "section_cells":CELLS,"unsupported_ids":unsupported,"cells_with_nonempty_properties":prop_count,
       "occupancy_only":occupancy,"native_import_attempted":False,
       "projection":"lossy_id_only_explicit" if allow_id_only else "strict_no_properties"}
    if unsupported: r["reason"]="unsupported_material_ids"
    elif prop_count and not allow_id_only:r["reason"]="block_properties_not_represented"
    else:r["status"]="ready_for_native_projection"
    return r
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--section",required=True,type=pathlib.Path,help="private exact section JSON")
    p.add_argument("--rust-bin",required=True,type=pathlib.Path,help="compiled native adapter")
    p.add_argument("--allow-id-only",action="store_true",help="explicitly discard known block properties; result is lossy")
    a=p.parse_args();r={"schema_version":1,"status":"rejected"}
    try:
        s=read_section(a.section);r=analyze(s,a.allow_id_only)
        if r["status"]=="ready_for_native_projection":
            ids="".join(s["palette"][i]["id"]+"\n" for i in s["states"])
            r["native_import_attempted"]=True
            proc=subprocess.run([str(a.rust_bin.resolve(strict=True))],input=ids,text=True,capture_output=True,timeout=10)
            native=json.loads(proc.stdout)
            check(proc.returncode==0 and native=={"status":"pass","scope":"projected_block_ids_only","section_cells_verified":4096,"native_world_cells_verified":24576,"save_roundtrip_bytes":12304},"native parity failure")
            r["native"]=native;r["status"]="pass"
    except (OSError,ValueError,subprocess.SubprocessError,RecursionError):
        r["status"]="rejected";r["reason"]="invalid_section_or_native_failure"
    print(json.dumps(r,ensure_ascii=True,sort_keys=True))
    return 0 if r["status"]=="pass" else 1
if __name__=="__main__":raise SystemExit(main())
