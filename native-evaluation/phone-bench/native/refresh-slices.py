#!/usr/bin/env python3
"""Regenerate the four checked-in MIT Rust excerpts; never imports the full game."""
import hashlib, subprocess, sys, tempfile
from pathlib import Path
if len(sys.argv) != 3: raise SystemExit("usage: refresh-slices.py DIR_WITH_arena.rs_AND_bounded.rs OPENCORE_CHECKOUT")
here=Path(__file__).resolve().parent
inputs,repo=map(lambda s:Path(s).resolve(),sys.argv[1:])
def checked(path,want):
    data=path.read_bytes()
    if hashlib.sha256(data).hexdigest()!=want: raise ValueError("Checksum mismatch: "+str(path))
    return data
items=[
    ('arena', 'experiments/arena/freelist/freelist.patch',
     '347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47',
     '22ade37a58e98d6a22f975405a70b25b2625397b80cced838e0ef8da921839bc',
     '559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98'),
    ('bounded','experiments/streaming/topk/topk.patch',
     '779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71',
     '3764eceedcae027aeec810359d70c79de3045b46b9d851f1164de53ea59be457',
     '92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed')]
with tempfile.TemporaryDirectory() as t:
    for name,path,old,patch_sha,new in items:
        src=inputs/(name+'.rs')
        a=checked(src,old)
        patch=checked(repo/'native-evaluation'/path,patch_sha)
        if name=='bounded':
            patch=patch[patch.index(b'--- a/crates/horizon-client-render/src/streaming/bounded.rs\n'):]
        target=Path(t)/(name+'.rs')
        subprocess.run(['patch','--batch','--fuzz=0','-s','-o',str(target),str(src)],input=patch,check=True)
        for mode,d in [('a',a),('b',checked(target,new))]:
            if name=='arena': d=d[d.index(b'/// Free vertex ranges:'):d.index(b'/// One vertex buffer of the arena;')]
            else:
                d=d[d.index(b'/// '):d.index(b'#[cfg(test)]')]
            out=here/'src'/(name+'_'+mode+'.inc.rs')
            out.write_bytes(b'// Upstream MIT; see LICENSE-Starling-MIT and PROVENANCE.md.\n'+d)
