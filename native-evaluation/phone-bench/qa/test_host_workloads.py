#!/usr/bin/env python3
"""External, deterministic oracle for release executable JSON (Linux LP64, not device performance)."""
import argparse, json, subprocess, time
from pathlib import Path
P=argparse.ArgumentParser(description=__doc__);P.add_argument("exe",type=Path);P.add_argument("--out",type=Path)
a=P.parse_args(); exe=a.exe.resolve(); M=(1<<64)-1
def digest(items):
    h=0x8ca3f84de127b965
    for v in items:
        h=((((h<<11)|(h>>53)) & M)*0x9e3779b185ebca87 & M)^(v&M)
    return f"{h:016x}"
def top_oracle(n,k):
    cells=[((i%128-64)**2+(i//128-64)**2,i%128-64,i//128-64,1<<(i%24)) for i in range(n)]
    return digest(k for row in sorted(cells)[:k] for k in row)
def check(b,msg):
    if not b: raise ValueError(msg)
def verify(rep,profile):
    label,k,scale=("quick",6,1) if profile==0 else ("full",12,2)
    check(rep["schema_version"]==1 and rep["status"]=="ok" and rep["profile"]==label and rep["clock"]=="thread_cpu_ns", "envelope")
    check(rep["upstream"]=="97dd36553a67cbd7af3038603464f7725b9efaa0" and rep["candidate"]=="740940f2d591f8ebcc797710720d3df1b396a8a3", "source pin")
    cases=rep["results"]; ids=["freelist_fragmented_miss","freelist_first_hit","topk_shuffled","topk_descending"]
    check([r["id"] for r in cases]==ids, "required cases/order")
    sts=[]
    for i,r in enumerate(cases):
        seq=r["samples"];check(len(seq)==k and [s["order"] for s in seq]==["AB","BA"]*(k//2),"A/B order or number")
        check(all(type(s[n]) is int and s[n]>0 for s in seq for n in ("a_ns","b_ns")),"invalid CPU times")
        n,ops,room=(512,[4096,8192][i]*scale,0) if i<2 else (8192,12*scale,64)
        check((r["input_size"],r["operations"],r["room"])==(n,ops,room),"unexpected/unbounded workload budget")
        want=(digest(([M] if i==0 else [0])*ops) if i<2 else top_oracle(n,room))
        check(r["oracle_ok"] is True and r["output_digest_hex"]==want,f"independent correctness digest {ids[i]}")
        if i>1:
            # Bytes are Vec tuple scratch capacity, not allocator RSS. One tuple is 24B on tested LP64.
            mem=(r["a_scratch_capacity_bytes"],r["b_scratch_capacity_bytes"])
            check(mem[0]>=n*24 and room*24<=mem[1]<=max(32,room*2)*24, f"unexpected LP64 top-k budget {mem}")
        else: check("a_scratch_capacity_bytes" not in r and "b_scratch_capacity_bytes" not in r, "invented arena memory")
        sts.append((r["id"],want,ops,len(seq)))
    return sts
if a.out:a.out.mkdir(parents=True,exist_ok=True)
def run(profile,*more):
    st=time.monotonic();p=subprocess.run([str(exe),*profile,*more],capture_output=True,timeout=60)
    return p.returncode,json.loads(p.stdout),time.monotonic()-st
for bad in [[],["2"],["-1"],["bad"],["2147483648"]]:
    rc,rep,_=run(bad);check(rc!=0 and rep=={"schema_version":1,"status":"error","error":"invalid_profile"},f"bad CLI {bad}")
print("PASS five invalid invocations")
for profile in [0,1]:
    traces=[]
    for repeat in range(2):
        rc,rep,wall=run([str(profile)]);check(rc==0,"CLI failed")
        traces.append(verify(rep,profile))
        if a.out:(a.out/f"host-{rep['profile']}-{repeat}.json").write_text(json.dumps(rep,indent=2)+"\n")
        print(f"PASS {rep['profile']} repeat={repeat+1} wall_s={wall:.3f} digests="+",".join(t[1] for t in traces[-1]))
    check(traces[0]==traces[1],"nondeterministic trace or output")
print("PASS all four cases vs independent Python sort/occupancy-outcome oracle")
