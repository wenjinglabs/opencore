#!/usr/bin/env python3
"""Exact frozen actual presenter/default route + isolated fence gate."""
import argparse,hashlib,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent;P=D/'original-scene-egl-present';F=D/'original-scene-front-blit';S=D/'original-scene-service-3d'
PINS={P/'prepare.py':'03ac17cc00d4923e0e673996d6dc90c2501d7d27706f6b71329a37c8addbf560',
 P/'default-present.rs':'0fcc797a82cdf1b52aa9947ef2b9658210680e95761dce6b8a69f84ce263826a',
 P/'service-present.rs':'51c511b2ac33551ed58971d7b67b0c3292363abffbdd8313bd478605a185d2e7',
 P/'pbuffer.rs':'3ffc71691819b6cbb497a83c4f4762f74e17ff4aa922b9f29d541d268ec4aaaf',
 S/'presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d',
 F/'prepare.py':'9e6f65f599493657b542a404b347a0080fa456ae3615dc757ac8d19264343698',
 F/'modules-copy.rs':'660b832a92257d4e3f2bd06f82ad1f72fdf8556487946934cf7eae09dabc16ba',
 F/'fixture-copy.rs':'88a996f2df484e71341e4a46153b19b92895f88a848d659e08191599935ad6f6',
 F/'capture-copy.rs':'e27f07fa56e1f3f0cd950258a3784c7672fc85391aad70a4ada80c4f5590223a'}
def change(s,a,b):
 if s.count(a)!=1:raise SystemExit('approved source context mismatch')
 return s.replace(a,b)
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source pin mismatch')
 subprocess.run([sys.executable,str(P/'prepare.py'),str(out)],check=True)
 pr=out/'presenter.rs';s=pr.read_text()
 # Extract exact actual draw body; use same work/preflight/renderer but
 # stop at checked submissions, no glFinish or authority publication.
 a=s.index(" fn draw_inner(&mut self,s:&OriginalSession<'_>)->R<Receipt>{")
 b=s.index(' /// Explicit renderer reset under same live creating context.',a)
 inner=s[a:b]
 inner=change(inner,"fn draw_inner(&mut self,s:&OriginalSession<'_>)->R<Receipt>","fn submit_draw_inner(&mut self,s:&OriginalSession<'_>)->R<(usize,Receipt)>")
 inner=change(inner,'if sections!=SECTIONS||self.targets.finish_back().is_err(){','if sections!=SECTIONS{')
 old='  // Only after full draw and actual GL completion check publish back as\n  // new front and exact owner/scene receipt. No fallible operations after.\n'
 inner=change(inner,old,'  // Actual draw work submitted, not yet complete. Never publish here.\n')
 old='  self.targets.publish(back);self.front=Some(receipt);self.sequence=seq;inc(&mut self.counters.complete);\n  match mode{RenderMode::FloatCache=>inc(&mut self.counters.cache_frames),RenderMode::Diagnostic=>inc(&mut self.counters.diagnostic_frames)}\n  Ok(receipt)'
 inner=change(inner,old,'  Ok((back,receipt))')
 pr.write_text(s+'\nimpl Presenter{\n'+inner+'}\ninclude!("fence.rs");\n')
 s=out/'service.rs';s.write_text(s.read_text()+'\ninclude!("fence-service.rs");\n')
 for f in R.glob('*.rs'):(out/f.name).write_bytes(f.read_bytes())
if __name__=='__main__':main()
