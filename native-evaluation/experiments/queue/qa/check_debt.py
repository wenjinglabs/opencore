#!/usr/bin/env python3
"""Independent debt-threshold oracle coupled to exact V3 replacement/sweep helpers."""
import argparse,hashlib,re,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('candidate',type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
raw=a.candidate.read_bytes()
if hashlib.sha256(raw).hexdigest()!='312ccb159b0b1c417d03cbdd29de3a3e5670b56754f9c2a42972d54ea23a42fc':raise ValueError('wrong V3 source')
s=raw.decode()
def fun(n):
 m=re.search(r'^(    )?fn '+n+r'\(',s,re.M);indent=m.group(1) or ''
 return s[m.start():s.index('\n'+indent+'}',m.end())+len(indent)+2]
declarations=s[s.index('struct Queued {'):s.index('struct Shared {')]+fun('take_superseded_meshes')
gate=s[s.index('                self.sequence += 1;\n                replaced_mesh +='):s.index('                self.submit(',s.index('                replaced_mesh += '))]
tail=s[s.index('        if replaced_mesh != 0 {'):s.index('        self.cover_current = false;',s.index('        if replaced_mesh != 0 {'))]
scope=s[s.index('                let far: HashSet<(i32, i32)> = far.iter().copied().collect();'):s.index('                self.compile_started\n',s.index('                let far: HashSet<(i32, i32)> = far.iter().copied().collect();'))]
rst=s[s.index('        self.meshing.clear();',s.index('    pub fn reload_sections(')):s.index('        self.compile_started.clear();',s.index('    pub fn reload_sections('))]
text=(Path(__file__).resolve().parent/'debt_cases.rs').read_text().replace('/*DECL*/',declarations).replace('/*PRUNE*/',fun('prune_superseded_meshes')).replace('/*GATE*/',gate).replace('/*TAIL*/',tail).replace('/*FAR*/',scope).replace('/*RESET*/',rst)
with tempfile.TemporaryDirectory() as t:
 t=Path(t);f=t/'test.rs';f.write_text(text);subprocess.run([a.rustc,'--edition=2024','-Copt-level=2',str(f),'-o',str(t/'test')],check=True);subprocess.run([str(t/'test')],check=True)
