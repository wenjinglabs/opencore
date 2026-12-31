#!/usr/bin/env python3
"""Exercise exact source methods with a local epoch/worker/region substitute."""
from pathlib import Path
import argparse, csv, hashlib, io, json, os, statistics, subprocess, tempfile

HERE = Path(__file__).resolve().parent
BASE = "313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48"
CAND = "44a4148e65d863ec5e471b226877f9f10dd6069b929c90ce124e756a4caa1275"
PATCH = "148711eba7954d618bba75ce3034d8447efa6792c5cbd3253ccd0554160877a6"
pr = argparse.ArgumentParser(description=__doc__)
pr.add_argument("inputs", type=Path); pr.add_argument("--out", type=Path, required=True)
pr.add_argument("--pairs", type=int, default=9); pr.add_argument("--cpu", type=int)
pr.add_argument("--rustc", default="rustc"); pr.add_argument("--android-object", action="store_true")
a = pr.parse_args()
if a.pairs < 1: raise SystemExit("positive --pairs required")
if a.cpu is not None: os.sched_setaffinity(0, {a.cpu})
def pin(p, h):
    b=p.read_bytes()
    if hashlib.sha256(b).hexdigest()!=h: raise SystemExit("unexpected hash: "+str(p))
    return b.decode()
old=pin(a.inputs/"streaming.rs",BASE)
pin(a.inputs/"LICENSE","b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df")
pin(a.inputs/"THIRD_PARTY_NOTICES.md","7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a")
patch=pin(HERE/"prune.patch",PATCH)
def block(src, start, end):
    i=src.index(start); return src[i:src.index(end,i)]
with tempfile.TemporaryDirectory() as temp:
    t=Path(temp); src=t/"candidate.rs"; src.write_text(old)
    subprocess.run(["patch","--batch","--forward","--fuzz=0",str(src)],input=patch,text=True,check=True)
    new=pin(src,CAND)
    src.write_text(old)
    patch2=pin(HERE/"preflight.patch","14255ea915b84726df61edcd21e6585031abb1d58f20010d8934f4797bb44544")
    subprocess.run(["patch","--batch","--forward","--fuzz=0",str(src)],input=patch2,text=True,check=True)
    new2=pin(src,"58d0d84b8782fb93ac90ad96450920d7c4d2090617fee1f467df50ec50d0b978")
    assert new2.count("if self.meshing.len() != before {\n                    self.prune_superseded_meshes();")==1
    src.write_text(old)
    patch3=pin(HERE/"debt.patch","2ca7231e871b5e3fe1f296c854007dd9aa7b6f89fbcbf7b95f69d3b26dd3d8d1")
    subprocess.run(["patch","--batch","--forward","--fuzz=0",str(src)],input=patch3,text=True,check=True)
    new3=pin(src,"312ccb159b0b1c417d03cbdd29de3a3e5670b56754f9c2a42972d54ea23a42fc")
    assert new3.count("replaced_mesh += usize::from(self.meshing.insert((x, sy, z), self.sequence).is_some());")==1
    assert new3.count("self.mesh_prune_debt = self.mesh_prune_debt.saturating_add(replaced_mesh);")==1
    assert new3.count("self.prune_superseded_meshes(true);")==2 and new3.count("self.prune_superseded_meshes(false);")==1
    exe={}; a.out.mkdir(parents=True,exist_ok=True)
    for name,s in [("baseline",old),("candidate",new),("preflight",new2),("debt",new3)]:
        isnew=name!="baseline"
        ordered=block(s,"struct Queued {","struct Shared {")
        submit=block(s,"    fn submit(&mut self, at:","    /// Rank the queued jobs again")
        shared=block(s,"fn rank_again(","/// What `keep_unchanged_sections` found changed.")
        helper=block(s,"fn take_superseded_meshes(","/// The queued jobs' priorities computed again") if isnew else ""
        # Guard call, replacement trigger and reload ordering are anchored too.
        if name in ("candidate","preflight"):
            assert s.count("replaced_mesh |= self.meshing.insert((x, sy, z), self.sequence).is_some();")==1
            assert s.count("if replaced_mesh {\n            self.prune_superseded_meshes();\n        }")==1
            assert s.count("self.meshing.clear();\n        self.prune_superseded_meshes();\n        self.compile_started.clear();")==1
        code=(HERE/"probe.rs").read_text().replace("/*SOURCE_ORDERED*/",ordered).replace("/*SOURCE_SUBMIT*/",submit).replace("/*SOURCE_HELPERS*/",shared+helper)
        src=t/(name+".rs"); src.write_text(code)
        flags=[a.rustc,"--edition=2024","-Awarnings","-C","opt-level=3",str(src)]
        if isnew: flags+=["--cfg","candidate"]
        if name in ("preflight","debt"): flags+=["--cfg","preflight"]
        if name=="debt": flags+=["--cfg","debt"]
        out=t/name; exe[name]=out
        subprocess.run(flags+["-o",str(out)],check=True)
        check=subprocess.check_output([str(out),"qa"],text=True)
        (a.out/(name+"-qa.txt")).write_text(check)
        if a.android_object:
            obj=t/(name+".o"); subprocess.run(flags+["--target","aarch64-linux-android","--emit=obj","-o",str(obj)],check=True)
            b=obj.read_bytes(); assert b[:6]==b"\x7fELF\x02\x01" and int.from_bytes(b[16:18],"little")==1 and int.from_bytes(b[18:20],"little")==183
    rows=[]; checks={}; metrics={}
    for i in range(a.pairs):
        order=("baseline","candidate","preflight","debt")
        for j in range(4):
            name=order[(j+i)%4] if (i//4)%2==0 else order[(3-j+i)%4]
            for r in csv.DictReader(io.StringIO(subprocess.check_output([str(exe[name]),"bench"],text=True))):
                if checks.setdefault(r["case"],r["final_digest"])!=r["final_digest"]: raise ValueError("final mesh mismatch: "+str(r))
                metrics[i,name,r["case"]]=int(r["cpu_ns"])
                rows.append(dict(pair=i,version=name,**r))
    with (a.out/"paired.csv").open("w") as f:
        w=csv.DictWriter(f,rows[0].keys(),lineterminator="\n"); w.writeheader(); w.writerows(rows)
    summary={}
    for name in ("candidate","preflight","debt"):
        summary[name]={}
        for k in checks:
            ratios=[100*(metrics[i,name,k]/metrics[i,"baseline",k]-1) for i in range(a.pairs)]
            summary[name][k]={"median_paired_scheduler_cpu_pct":round(statistics.median(ratios),2),"faster_pairs":sum(x<0 for x in ratios),"pairs":len(ratios)}
    (a.out/"summary.json").write_text(json.dumps(summary,indent=2)+"\n")
    (a.out/"environment.txt").write_text(subprocess.check_output([a.rustc,"-Vv"],text=True)+f"affinity={sorted(os.sched_getaffinity(0))}\nSingle-thread mock executor, Linux CLOCK_THREAD_CPUTIME_ID\n")
    print(summary)
