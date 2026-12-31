#!/usr/bin/env python3
"""Generate checked integration patch + replay historical exact scheduling loops, not the full game."""
from pathlib import Path
import difflib,hashlib,subprocess,argparse,tempfile
p=argparse.ArgumentParser();p.add_argument('variant',type=Path);p.add_argument('rustc',type=Path);p.add_argument('--source',type=Path,required=True);p.add_argument('--qa',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
a.output.mkdir(exist_ok=True,parents=True);a.rustc=a.rustc.resolve()
v1=a.source/'topk'/'crates/horizon-client-render/src'
src=(v1/'streaming.rs').read_text(); bm=(v1/'streaming/bounded.rs').read_text()
sha=lambda bs:hashlib.sha256(bs).hexdigest()
assert sha(src.encode())=='1ec816a41bfc229e497633cb4558a54470b72a74af76c3c2dd95630cb69906c8'
assert sha(bm.encode())=='92e4bd9d3588b7abb254a900621375bf725b4e06c668f5cdd4fd506ca1c5b1ed'
s=src
repls=[('use bounded::{nearest_first, push_nearest};','use bounded::Adaptive;'),
        ('let mut cutoff = None;\n        for &(x, z) in world.dirty_light', 'let mut selection = Adaptive::with_scratch(room, light);\n        for &(x, z) in world.dirty_light'),
        ('push_nearest(&mut light, room, &mut cutoff, (self.distance(x, z), x, z));','selection.push((self.distance(x, z), x, z));'),
        ('nearest_first(&mut light, room);','light = selection.finish();'),
        ('let mut cutoff = None;\n        columns.extend','let mut selection = Adaptive::with_scratch(room, candidates);\n        columns.extend'),
        ('push_nearest(&mut candidates, room, &mut cutoff, (self.distance(x, z), x, z, sections));','selection.push((self.distance(x, z), x, z, sections));'),
        ('nearest_first(&mut candidates, room);','candidates = selection.finish();')]
for old,new in repls:
 assert s.count(old)==1,old
 s=s.replace(old,new)
h=bm[:bm.index('/// Keep only candidates')]+a.variant.read_text()+ '\n' + bm[bm.index('/// The nearest `room`'):]
# Keep nearest_first for upstream's original unit tests and avoid stale occupied API.
h=h.replace('pub(super) fn nearest_first<T: Ord>', '#[cfg(test)]\npub(super) fn nearest_first<T: Ord>')
pieces=[]
for path,b,c in [('crates/horizon-client-render/src/streaming.rs',src,s),('crates/horizon-client-render/src/streaming/bounded.rs',bm,h)]:
 pieces.extend(difflib.unified_diff(b.splitlines(True),c.splitlines(True),fromfile='a/'+path,tofile='b/'+path,n=3))
(a.output/'adaptive-vs-v1.patch').write_text(''.join(pieces))
mask=(a.source/'base/section_mask.rs').read_text();assert sha(mask.encode())=='032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c'
la=s.index('        // for again, from the current centre, as capacity frees.');la=s.index('\n',la)+1;lb=s.index('        hz_laps.lap("st_light");',la)
ma=s.index('        // sections, and columns waiting for light cost one look per frame.');ma=s.index('\n',ma)+1;mb=s.index('        self.cover_current = false;',ma)
shim=(a.qa/'shim.rs').read_text()
# shim uses no selector; production light and mesh slices below are verbatim.
main='#![allow(dead_code,unused_variables)]\nmod bounded;mod section_mask;use bounded::Adaptive;use section_mask::SectionMask;\n'+shim+'''
impl Engine{fn actual(&mut self,world:&mut World){
let(mut light,mut gone,mut columns,mut candidates)=(Vec::new(),Vec::new(),Vec::<(C,SectionMask)>::new(),Vec::new());let hz_laps=Laps;
'''+s[la:lb]+s[ma:mb]+'\n}}\n'+(a.qa/'cases.rs').read_text()
with tempfile.TemporaryDirectory(dir=a.output) as d:
 wd=Path(d)
 for f,content in [('main.rs',main),('bounded.rs',h),('section_mask.rs',mask)]: (wd/f).write_text(content)
 subprocess.run([str(a.rustc),'--edition=2024','-Copt-level=2',str(wd/'main.rs'),'-o',str(wd/'probe')],check=True)
 out=subprocess.check_output([str(wd/'probe'),'adaptive'],text=True);print(out,end='');(a.output/'replay.txt').write_text(out)
