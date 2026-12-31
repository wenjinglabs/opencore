#!/usr/bin/env python3
"""Build exact pinned queue methods inside independent deterministic scheduler/interleaving tests."""
import argparse,hashlib,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('base',type=Path);p.add_argument('candidate',type=Path);p.add_argument('--preflight',type=Path);p.add_argument('--unload',type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
def load(path,sha):
    raw=path.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=sha:raise RuntimeError('unexpected source '+str(path))
    return raw.decode()
b=load(a.base,'313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48')
c=load(a.candidate,'44a4148e65d863ec5e471b226877f9f10dd6069b929c90ce124e756a4caa1275')
def fun(s,name):
    import re
    m=re.search(r'^(    )?(?:pub )?fn '+name+r'\(',s,re.M)
    if not m:raise RuntimeError(name)
    indent=m.group(1) or ''
    return s[m.start():s.index('\n'+indent+'}',m.end())+len(indent)+2]
def area(s,x,y):
    i=s.index(x);return s[i:s.index(y,i)]
here=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
    wd=Path(tmp)
    variants=[('base',b),('candidate',c)]
    if a.preflight:variants.append(('preflight',load(a.preflight,'58d0d84b8782fb93ac90ad96450920d7c4d2090617fee1f467df50ec50d0b978')))
    if a.unload:variants.append(('unload',load(a.unload,'c2b22ef4b6c72007536f3aadaf3344dc69dc70ebcfdfef45afa0e3b2cfb1d9cd')))
    for label,s in variants:
        stale=label in ('candidate','preflight')
        dec=area(s,'struct Queued {','struct Shared {')
        fns='\n'.join(fun(s,n) for n in ['rank_again','release_columns','forget_pending_sections'])
        if stale:fns+='\n'+fun(s,'take_superseded_meshes')
        methods='\n'.join(fun(s,n) for n in ['next','submit','reload_sections','forget_columns'])
        if stale:methods+='\n'+fun(s,'prune_superseded_meshes')
        else:methods+='\nfn prune_superseded_meshes(&self){}'
        arm=area(s,'                Done::Meshed(x, sy, z, mesh, seq) => {','\n            }\n        }\n        hz_laps.lap("st_results")')
        pop=area(s,'        let Some(job) = self.shared.queue.lock().unwrap().pop() else {','        let started = job_stats::enabled()')
        gate=area(s,'                self.sequence += 1;\n                '+('replaced_mesh |= ' if stale else '')+'self.meshing.insert','                self.submit(')
        far=area(s,'                let far: HashSet<(i32, i32)> = far.iter().copied().collect();','                world\n                    .dirty_sections')
        tests=(here/'queue_cases.rs').read_text()
        src=tests.replace('/*DECL*/',dec+fns).replace('/*METHODS*/',methods).replace('/*RESULT_ARM*/',arm).replace('/*POP*/',pop).replace('/*GATE*/',gate).replace('/*FAR*/',far)
        f=wd/(label+'.rs');f.write_text(src);args=[a.rustc,'--edition=2024','-Copt-level=2',str(f),'-o',str(wd/label)]
        if stale:args+=['--cfg','candidate']
        if label in ('preflight','unload'):args+=['--cfg',label]
        subprocess.run(args,check=True);print(label,flush=True);subprocess.run([str(wd/label)],check=True)
