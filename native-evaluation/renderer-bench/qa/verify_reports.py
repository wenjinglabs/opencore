#!/usr/bin/env python3
"""Validate the exact historical Starling CPU-only renderer fixture records.
No inference about Android hardware from Linux or device-origin claims.
"""
import argparse, copy, csv, io, json, re, subprocess, tempfile, time
from collections import defaultdict, Counter
from pathlib import Path

CAP = 1024 * 1024
ARCHS = {"host": ("x86_64", "linux"), "android": ("aarch64", "android")}
PIN = "97dd36553a67cbd7af3038603464f7725b9efaa0"
PADDING_HEADER = {
    "schema_version":1, "status":"ok", "kind":"standalone_padding_cpu",
    "upstream":PIN, "a_blob":"9c87aecdaed8b44b4f7e5f913294019a64f7a120",
    "b_blob":"caeadad09079723b769e2595a7cfe124b92679ec",
    "clock":"thread_cpu_ns","oracle_cases":7680,"oracle_cells_per_variant":61440000,
}
HARNESS = "c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf"
SIDES_ORACLE = {"mask_triples":2315264,"view_and_every_triples":98304,"mixed_fixture_triples":14000}
COLUMNS = "case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum".split(",")
TIMES = ("a_thread_ns","b_thread_ns","c_thread_ns")
ORDERS = {"ABC","ACB","BCA","BAC","CAB","CBA"}
MAXU64 = (1<<64)-1

def require(ok,msg):
    if not ok: raise ValueError(msg)

def number(n,name,lo=1,hi=MAXU64):
    require(type(n) is int and lo<=n<=hi, name)
    return n

def dec(s,name,lo=1,hi=MAXU64):
    require(type(s) is str and re.fullmatch(r"(?:0|[1-9][0-9]{0,19})",s),name)
    return number(int(s),name,lo,hi)

def same(a,b,context):
    require(type(a)==type(b) and a==b,context)

def object_pairs(pairs):
    obj={}
    for k,v in pairs:
        require(k not in obj,"duplicate key")
        obj[k]=v
    return obj

def bad_constant(_): raise ValueError("nonfinite")
def loads(raw):
    require(isinstance(raw,bytes) and 0<len(raw)<=CAP,"size")
    return json.loads(raw.decode("utf-8"),object_pairs_hook=object_pairs,parse_constant=bad_constant)

def validate_padding(obj, profile, target, reference):
    arch,os=ARCHS[target]
    want=dict(PADDING_HEADER,target_arch=arch,target_os=os,profile=profile)
    same(set(obj),set(want)|{"elapsed_wall_ms","results"},"padding keys")
    for k,v in want.items(): same(obj[k],v,k)
    wall=number(obj["elapsed_wall_ms"],"wall")
    pairs,fills=(6,192) if profile=="quick" else (12,1024)
    ref={r["id"]:r["output_digest_hex"] for r in reference["results"]}
    same(len(obj["results"]),12,"case count")
    seen={}
    total=0
    for r in obj["results"]:
        same(set(r),{"id","oracle_ok","output_digest_hex","padded_cells","section_fills","samples"},"padding case fields")
        ident=r["id"]
        require(ident in ref and ident not in seen,"wrong/missing/duplicate case")
        same(r["output_digest_hex"],ref[ident],ident+" digest")
        same(r["oracle_ok"],True,ident+" oracle")
        same(r["padded_cells"],8000,"cells")
        same(r["section_fills"],fills,"work size")
        same(len(r["samples"]),pairs,"paired count")
        for i,s in enumerate(r["samples"]):
            same(set(s),{"order","a_ns","b_ns"},"pair fields")
            same(s["order"],["AB","BA"][i%2],"alternate pair order")
            total+=number(s["a_ns"],"A timing")+number(s["b_ns"],"B timing")
        seen[ident]=r["output_digest_hex"]
    same(seen,ref,"all digests")
    require(total<=(wall+1)*1_000_000,"serial CPU timings exceed encompassing wall time")
    return seen, pairs*len(seen)

def parse_rows(raw):
    require(isinstance(raw,str) and 0<len(raw)<=131072,"CSV length")
    rows=csv.DictReader(io.StringIO(raw,newline=""),strict=True)
    same(rows.fieldnames,COLUMNS,"CSV columns")
    result={}
    for r in rows:
        same(set(r),set(COLUMNS),"CSV row columns")
        require(all(v is not None for v in r.values()),"short row")
        key=r["case"],dec(r["round"],"round",lo=0,hi=23)
        require(key not in result,"duplicate CSV")
        require(r["order"] in ORDERS,"order")
        dec(r["queries"],"queries",hi=512000);dec(r["callbacks_per_cycle"],"callbacks",lo=0)
        for field in TIMES:dec(r[field],field)
        for k in ("trace_checksum","fixture_checksum"):require(re.fullmatch(r"[a-f0-9]{16}",r[k]),k)
        require(len(result)<168,"row limit exceeded")
        result[key]=r
    return result
def deterministic(rows):
    return {key:{k:v for k,v in r.items() if k not in TIMES} for key,r in rows.items()}

def validate_sides(obj,profile,target,ref):
    arch,os=ARCHS[target]
    want={"schema_version":1,"status":"ok","kind":"standalone_sides_cpu","target_arch":arch,"target_os":os,"profile":profile,"clock":"thread_cpu_ns","upstream":PIN,"harness_sha256":HARNESS,"oracle":SIDES_ORACLE}
    same(set(obj),set(want)|{"csv","elapsed_wall_ms"},"sides envelope keys")
    for k,v in want.items():same(obj[k],v,k)
    for k,v in SIDES_ORACLE.items():same(obj["oracle"][k],v,k)
    rows=parse_rows(obj["csv"]);expected=parse_rows(ref)
    wall=number(obj["elapsed_wall_ms"],"sides wall")
    require(sum(int(r[k]) for r in rows.values() for k in TIMES)<=(wall+1)*1_000_000,"sides serial CPU timings exceed encompassing wall time")
    rounds,queries=(6,32000) if profile=="quick" else (24,512000)
    same(len(rows),rounds*7,"CSV row count")
    require(all(int(r["queries"])==queries for r in rows.values()),"queries per row")
    same(deterministic(rows),deterministic(expected),"deterministic historical record/order/checksum/callback mismatch")
    orders=defaultdict(list)
    for key,row in rows.items():orders[key[0]].append((key[1],row["order"]))
    for case,order in orders.items():
        order.sort();same([i for i,_ in order],list(range(rounds)),case+" rounds")
        for i in range(0,len(order),6):same({o for _,o in order[i:i+6]},ORDERS,case+" balanced six-arm permutation block")
    return deterministic(rows),len(rows)

def references(repo):
    p=repo/"native-evaluation/experiments/mesher-device"
    pad=loads((p/"padding/host-quick.json").read_bytes())
    qs=(p/"sides-android/host-quick.csv").read_text()
    fs=(p/"../mesher-followup/sides/host.csv").read_text()
    return pad,{"quick":qs,"full":fs}

def validate(rep,suite,profile,target,refs):
    pad,sides=refs
    if suite=="padding":return validate_padding(rep,profile,target,pad)
    return validate_sides(rep,profile,target,sides[profile])

def corrupt(rep,suite):
    yield dict(rep,status="error")
    yield dict(rep,target_arch="Unspecified")
    yield dict(rep,profile="bogus")
    if suite=="padding":
        for k,v in [("oracle_cases",7679),("clock","wall"),("elapsed_wall_ms",1)]:
            yield dict(rep,**{k:v})
        for k,v in [("output_digest_hex","0"*16),("oracle_ok",False),("section_fills",0),("padded_cells",7999)]:
            x=copy.deepcopy(rep);x["results"][0][k]=v;yield x
        for k,v in [("order","BA"),("a_ns",0),("a_ns",True),("b_ns",2**64)]:
            x=copy.deepcopy(rep);x["results"][0]["samples"][0][k]=v;yield x
        x=copy.deepcopy(rep);x["results"].append(x["results"][0]);yield x
    else:
        yield dict(rep,oracle=dict(rep["oracle"],mask_triples=0))
        lines=rep["csv"].splitlines();data=lines[1].split(",")
        for i,v in [(1,"24"),(2,"ABC" if data[2]!="ABC" else "BAC"),(3,"1"),(4,"0"),(5,"-5"),(6,str(2**64)),(7,"0"*16),(8,"99999"),(9,"0"*16)]:
            z=data.copy();z[i]=v;yield dict(rep,csv="\n".join([lines[0],",".join(z),*lines[2:]])+"\n")
        yield dict(rep,csv="\n".join(lines+[lines[1]])+"\n")
        yield dict(rep,csv="\n".join(lines[:-1])+"\n")
        yield dict(rep,csv="\n".join(lines[:1])+"\n")

def run(exe,args,timeout=180):
    t=time.monotonic();p=subprocess.run([str(exe),*args],capture_output=True,timeout=timeout)
    return p.returncode,loads(p.stdout),p.stdout,time.monotonic()-t

def main():
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument("repo",type=Path);a.add_argument("--exe",type=Path);a.add_argument("--out",type=Path);a.add_argument("--suites",nargs="*",default=["padding","sides"]);a.add_argument("--profile",nargs="*",default=["quick","full"]);a.add_argument("--repeat",type=int,default=1)
    a.add_argument("--report",type=Path,help="instead validate a single device or host payload")
    a.add_argument("--target",choices=ARCHS,default="host")
    args=a.parse_args();refs=references(args.repo)
    if args.report:
        rep=loads(args.report.read_bytes())
        suite="padding" if rep["kind"]=="standalone_padding_cpu" else "sides"
        _,n=validate(rep,suite,rep["profile"],args.target,refs);print("PASS",suite,n)
        return
    exe=args.exe.resolve()
    for bogus in [[],["0"],["2","0"],["0","2"],["-1","0"],["0","-1"],["invalid","0"]]:
        rc,rep,_,_=run(exe,bogus)
        require(rc!=0 and rep.get("schema_version")==1 and rep.get("status")=="error","accepted invalid CLI "+str(bogus))
    print("PASS invalid numeric/missing/non-numeric profile/suite",flush=True)
    for suite in args.suites:
        si=["padding","sides"].index(suite)
        for profile in args.profile:
            pi=["quick","full"].index(profile)
            results=[]
            for i in range(args.repeat):
                rc,rep,data,wall=run(exe,[str(si),str(pi)])
                require(rc==0,"runtime failure "+str(rep)[:150])
                truth,count=validate(rep,suite,profile,"host",refs)
                results.append(truth)
                if i>0:same(results[i],results[0],"repeat deterministic fields")
                rejected=0
                for bad in corrupt(rep,suite):
                    try:validate(bad,suite,profile,"host",refs)
                    except (ValueError,TypeError,KeyError,AttributeError,csv.Error):rejected+=1
                    else:raise ValueError("corrupted payload unexpectedly accepted")
                if args.out:args.out.mkdir(parents=True,exist_ok=True);(args.out/f"{suite}-{profile}-{i}.json").write_bytes(data)
                print(f"PASS {suite} {profile} repeat={i+1} deterministic_records={count} rejected_mutations={rejected} wall_s={wall:.2f}",flush=True)
if __name__=="__main__":main()
