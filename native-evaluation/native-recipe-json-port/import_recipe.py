#!/usr/bin/env python3
"""Explicit data-only subset of Java 1.21.8 crafting JSON → candidate NRECIPE1."""
import argparse,json,os,re,stat,sys
from collections import Counter
class Refused(ValueError):pass
def need(ok,msg):
    if not ok:raise Refused(msg)
def resource(s):
    return type(s) is str and len(s)<=96 and re.fullmatch(r"[a-z0-9_.-]{1,48}:[a-z0-9_./-]{1,95}",s) is not None
def owner_of(s):return s.split(":",1)[0]
def read_json(path,limit):
    fd=os.open(path,os.O_RDONLY|os.O_CLOEXEC|os.O_NOFOLLOW|os.O_NONBLOCK)
    try:
        st=os.fstat(fd);need(stat.S_ISREG(st.st_mode) and 0<st.st_size<=limit,"input type/size")
        f=os.fdopen(fd,"rb");fd=-1
        with f:
            raw=f.read(limit+1);end=os.fstat(f.fileno())
            need(len(raw)==st.st_size and (st.st_size,st.st_mtime_ns,st.st_ctime_ns)==
                  (end.st_size,end.st_mtime_ns,end.st_ctime_ns),"input changed")
    finally:
        if fd>=0:os.close(fd)
    def strict(pairs):
        v={}
        for k,x in pairs:
            need(k not in v,"duplicate JSON key");v[k]=x
        return v
    def bad(_):raise Refused("noninteger JSON value")
    try:return json.loads(raw.decode("utf-8"),object_pairs_hook=strict,parse_float=bad,parse_constant=bad)
    except (ValueError,UnicodeError,RecursionError) as e:
        if isinstance(e,Refused):raise
        raise Refused("invalid JSON") from e
def parse_map(data):
    need(type(data) is dict and set(data)=={"schema_version","owner","pack_fingerprint","item_map","grids","reflect_horizontal","semantic_scope","metadata_policy"},"mapping schema")
    owner=data["owner"];fp=data["pack_fingerprint"];items=data["item_map"];grids=data["grids"];reflect=data["reflect_horizontal"]
    need(type(data["schema_version"]) is int and data["schema_version"]==1,"mapping version")
    need(data["semantic_scope"]=="plain_exact_items_no_remainder_or_components" and
         data["metadata_policy"]=="omit_recipe_book_ui_only","explicit narrow semantic/metadata policy")
    need(type(owner) is str and re.fullmatch("[a-z0-9_.-]{1,48}",owner) and owner not in ("minecraft","opencore"),"owner")
    need(type(fp) is str and re.fullmatch("[0-9a-f]{64}",fp),"pack fingerprint")
    need(type(items) is dict and 1<=len(items)<=1024 and all(resource(k) and resource(v) and k!="minecraft:air" for k,v in items.items()),"explicit item map")
    need(len(set(items.values()))==len(items),"noninjective mapping")
    need(type(grids) is list and 1<=len(grids)<=2 and all(type(x) is int and x in (2,3) for x in grids) and len(set(grids))==len(grids),"grid policy")
    need(type(reflect) is bool,"explicit reflect policy")
    return owner,fp,items,sorted(grids),reflect
def metadata(data):
    # Accepted optional book/UI-only fields; intentionally no native book/unlock UI.
    if "category" in data:need(data["category"] in ("building","redstone","equipment","misc"),"unknown category")
    if "group" in data:need(type(data["group"]) is str and len(data["group"])<=96 and data["group"].isascii() and all(32<=ord(c)<=126 for c in data["group"]),"group bounds")
    if "show_notification" in data:need(type(data["show_notification"]) is bool,"notification type")
def convert(mapping,entries):
    owner,fp,items,grids,reflect=parse_map(mapping)
    need(1<=len(entries)<=128,"recipe bound")
    need(len({name for name,_ in entries})==len(entries),"duplicate logical recipe")
    def mapped(s):
        need(resource(s) and s!="minecraft:air" and s in items,"unmapped/non-exact ingredient")
        return items[s]
    rows=[]
    for name,data in sorted(entries,key=lambda x:x[0]):
        need(resource(name) and owner_of(name)==owner,"target recipe owner")
        need(type(data) is dict and "type" in data and "result" in data,"recipe object")
        kind=data["type"];meta={"type","result","group","category","show_notification"}
        need(type(kind) is str and kind in ("minecraft:crafting_shaped","minecraft:crafting_shapeless"),"unsupported recipe type")
        result=data["result"];need(type(result) is dict and set(result) in ({"id"},{"id","count"}),"unsupported result/component shape")
        output=mapped(result["id"]);count=result.get("count",1)
        need(owner_of(output)==owner and type(count) is int and 1<=count<=64,"output owner/count")
        metadata(data)
        if kind=="minecraft:crafting_shapeless":
            need(set(data)<=meta|{"ingredients"} and "ingredients" in data,"unexpected shapeless field")
            raw=data["ingredients"];need(type(raw) is list and 1<=len(raw)<=9,"ingredient list")
            bag=Counter(mapped(x) for x in raw)
            rows.append(("recipe",name,"shapeless",output,str(count),*(k+"="+str(v) for k,v in sorted(bag.items()))))
        else:
            need(set(data)<=meta|{"pattern","key"} and {"pattern","key"}<=set(data),"unexpected shaped field")
            pattern=data["pattern"];key=data["key"]
            need(type(pattern) is list and 1<=len(pattern)<=3 and all(type(r) is str and 1<=len(r)<=3 and r.isascii() and all(32<=ord(c)<=126 for c in r) for r in pattern),"pattern")
            h,w=len(pattern),len(pattern[0]);need(all(len(r)==w for r in pattern),"rectangular pattern")
            # Narrow tight rectangle, not silent trimming or arbitrary geometry.
            need(any(c!=" " for c in pattern[0]) and any(c!=" " for c in pattern[-1]) and
                 any(r[0]!=" " for r in pattern) and any(r[-1]!=" " for r in pattern),"empty outer row/column")
            used=set("".join(pattern))-{" "}
            need(type(key) is dict and set(key)==used and all(len(k)==1 for k in key),"exact pattern key set")
            resolved={k:mapped(v)+"=1" for k,v in key.items()}
            shape=[[resolved[c] if c!=" " else "-" for c in r] for r in pattern]
            variants=set()
            for g in grids:
                if w>g or h>g:continue
                for orientation in ([shape,[r[::-1] for r in shape]] if reflect else [shape]):
                    for y in range(g-h+1):
                        for x in range(g-w+1):
                            cells=["-"]*(g*g)
                            for dy,row in enumerate(orientation):
                                for dx,c in enumerate(row):cells[(y+dy)*g+x+dx]=c
                            variants.add((g,tuple(cells)))
            need(1<=len(variants)<=26,"no matching allowed grid or geometry bound")
            for i,(g,cells) in enumerate(sorted(variants)):
                variant=name+"/__port_v1_"+format(i,"02d")
                need(resource(variant),"generated name bound")
                rows.append(("recipe",variant,"shaped"+str(g),output,str(count),*cells))
        need(len(rows)<=1023,"expanded document recipe bound")
    names=[r[1] for r in rows];need(len(set(names))==len(names),"expanded name collision")
    # Authoritative old/new geometry, bag conflict, stack, DAG and pack item
    # policy intentionally checked by the existing exact native registry.
    lines=["\t".join(("NRECIPE1",owner,fp))]+["\t".join(r) for r in sorted(rows,key=lambda r:r[1])]
    need(all(len(x.encode("ascii"))<=512 for x in lines),"row length")
    out="\n".join(lines)+"\n";need(len(out.encode("ascii"))<=65536,"document size")
    return out
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--map",required=True)
    p.add_argument("--recipe",action="append",required=True,help="explicit target resource name=local JSON path")
    args=p.parse_args()
    try:
        need(1<=len(args.recipe)<=128,"recipe bound")
        mapping=read_json(args.map,65536);rows=[]
        for x in args.recipe:
            name,sep,path=x.partition("=");need(sep and resource(name) and path,"explicit recipe argument")
            rows.append((name,read_json(path,16384)))
        print(convert(mapping,rows),end="")
    except (Refused,OSError,UnicodeError,TypeError) as e:
        p.exit(2,"recipe import refused: "+(str(e) if isinstance(e,Refused) else "input failure")+"\n")
if __name__=="__main__":main()
