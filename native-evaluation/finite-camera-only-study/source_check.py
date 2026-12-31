#!/usr/bin/env python3
from pathlib import Path
import sys,hashlib
root=Path(sys.argv[1])
def text(v,f):return (root/v/f).read_text()
def extract(s,start,end):
 a=s.index(start);b=s.index(end,a);return s[a:b].encode()
for label,f,start,end in [
 ('step_shared','controller.rs','    pub fn step_shared(','    // Exact original ray/action gate'),
 ('legacy_Game','controller.rs','impl Game<World> {','impl<W:PlayWorld> Game<W> {'),
 ('original_advance','original.rs','    fn advance(','    pub fn step('),
 ('window_step','session_scene.rs','    pub fn step(&mut self,dt:', '        Ok(())\n    }'),
]:
 a=extract(text('A',f),start,end);q=extract(text('Q',f),start,end);assert a==q,label
 print(label,hashlib.sha256(a).hexdigest(),len(a))
for f in ('generator.rs','delta.rs','prepared.rs','pair.rs','finite.rs','world.rs'):
 a=(root/'A'/f).read_bytes();q=(root/'Q'/f).read_bytes();assert a==q
 print(f,hashlib.sha256(a).hexdigest(),len(a))
