#!/usr/bin/env python3
"""Verify the fixed source and compile/exercise its actual prune wrapper/helper and heap ordering."""
import hashlib, os, subprocess, sys, tempfile
from pathlib import Path
if len(sys.argv) != 3: raise SystemExit("usage: python3 check_prune.py BASE_STREAMING_RS CANDIDATE_RS")
base, cand = [Path(x).read_bytes() for x in sys.argv[1:]]
def verify(data, sha): assert hashlib.sha256(data).hexdigest() == sha
verify(base, "313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48")
v2 = hashlib.sha256(cand).hexdigest() == "58d0d84b8782fb93ac90ad96450920d7c4d2090617fee1f467df50ec50d0b978"
if not v2: verify(cand, "44a4148e65d863ec5e471b226877f9f10dd6069b929c90ce124e756a4caa1275")
s,orig = cand.decode(),base.decode()
def block(s, name):
    i=s.index(name); k=s.index("{",i); b=1
    while b:
        k+=1
        if s[k]=="{": b+=1
        if s[k]=="}": b-=1
    return s[i:k+1]
assert s.count("self.prune_superseded_meshes();") == (3 if v2 else 2)
if v2:
 assert "self.meshing.retain(|k, _| !far.contains(&(k.0, k.2)));\n                if self.meshing.len() != before {\n                    self.prune_superseded_meshes();" in s
assert "self.meshing.clear();\n        self.prune_superseded_meshes();" in s
assert "if replaced_mesh {\n            self.prune_superseded_meshes();" in s
assert s.count("replaced_mesh |= self.meshing.insert((x, sy, z), self.sequence).is_some();")==1
# Assert scope of several safety gates separately from the toy payloads below.
for n in ["struct Queued {","impl PartialEq for Queued", "impl Ord for Queued",
          "fn run(&self, worker: usize)", "fn rank_again(", "fn release_columns(",
          "pub fn forget_columns(", "pub fn abort_generation("]:
    assert block(s,n)==block(orig,n)
start="Done::Meshed(x, sy, z, mesh, seq) => {"
assert block(s,start)==block(orig,start)
assert "self.meshing.get(&(x, sy, z)) != Some(&seq)" in block(s,start)
defs=s[s.index("struct Queued {"):s.index("struct Shared {")]
h=block(s,"fn take_superseded_meshes(")
m=block(s,"fn prune_superseded_meshes(&self)")
rank=block(s,"fn rank_again("); release=block(s,"fn release_columns(")
with tempfile.TemporaryDirectory() as d:
    wd=Path(d); code=(Path(__file__).parent/"prune_oracle.rs").read_text()
    for old,new in [("/* QUEUED */", defs), ("/* HELPER */", h), ("/* WRAPPER */",m),("/* RANK */",rank),("/* RELEASE */",release)]:
        assert code.count(old)==1;code=code.replace(old,new)
    p=wd/"main.rs"; p.write_text(code)
    subprocess.run([os.getenv("RUSTC","rustc"),"--edition=2024","-C","opt-level=2","-A","dead_code",str(p),"-o",str(wd/"check")],check=True)
    subprocess.run([str(wd/"check")],check=True)
