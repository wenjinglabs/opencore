#!/usr/bin/env python3
"""Exact actual presenter; generated D24 baseline admission and isolated direct work."""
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
 F/'capture-copy.rs':'e27f07fa56e1f3f0cd950258a3784c7672fc85391aad70a4ada80c4f5590223a',
 (D/'section-pose-local-ring'/'prepare.py'):'616d787beb654b39716d3af919c15301f011735c42f590cadc4ae34b123721d5'}
def change(s,a,b):
 if s.count(a)!=1:raise SystemExit('approved source context mismatch')
 return s.replace(a,b)
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source pin mismatch')
 subprocess.run([sys.executable,str(P/'prepare.py'),str(out)],check=True)
 pr=out/'presenter.rs';s=pr.read_text()
 # Both arms use the identical exact D24 default surface. Baseline only
 # changes its D0 admission predicates, not copy mask or rendering.
 pp=out/'default-present.rs';v=pp.read_text()
 v=change(v,'depth_bits!=0||stencil_bits!=0','depth_bits!=24||stencil_bits!=0')
 v=change(v,'get(0x3020)?!=32','get(0x3020)?!=32||get(0x3033)?!=1')
 v=change(v,'if bits!=[8,8,8,8,0,0,0,0]','if bits!=[8,8,8,8,24,0,0,0]')
 v=change(v,'let good=query(0x8cd0)==0x8218','let depth=|p:u32|->i32{let mut n=0;unsafe{glGetFramebufferAttachmentParameteriv(DRAW_FB,0x1801,p,&mut n)}n};\n let good=depth(0x8cd0)==0x8218&&depth(0x8216)==24&&depth(0x8217)==0&&depth(0x8211)==0x8c17&&query(0x8cd0)==0x8218')
 pp.write_text(v)
 # Construct exact existing renderer/proof/cache object with no private
 # framebuffer/texture allocation. Never expose through baseline façade.
 a=s.index(" pub fn new(registry:")
 b=s.index(" pub fn counters",a)
 new=s[a:b]
 new=change(new,"pub fn new(","fn new_direct_renderer(")
 new=change(new,"let logical=budget.validate(surface)?;","let _=budget.validate(surface)?;")
 new=change(new,"let targets=Targets::new(surface,logical)?;","let targets=Targets{surface,context:context().ok_or(RenderError::Context)?,targets:[Target::default();2],front:None,logical_bytes:0};")
 a=s.index(" fn draw_inner(&mut self,s:&OriginalSession<'_>)->R<Receipt>{")
 b=s.index(" /// Explicit renderer reset under same live creating context.",a)
 inner=s[a:b]
 inner=change(inner,"fn draw_inner(","fn direct_work(")
 inner=change(inner,"if !self.targets.valid(){return Err(RenderError::Context)}","if context()!=Some(self.targets.context)||!self.token.transfer_current(){return Err(RenderError::Context)}")
 inner=change(inner,"let back=match self.targets.begin_back(){Ok(v)=>v,Err(e)=>{self.fault=true;return Err(e)}};","unsafe{glBindFramebuffer(FB,0);glDisable(DITHER);}gl_ok()?;")
 inner=change(inner,"  // Only after full draw and actual GL completion check publish back as\n  // new front and exact owner/scene receipt. No fallible operations after.","  // Real completed default-back render work; the distinct wrapper must still\n  // validate and swap. This local record is not a front authority.")
 inner=change(inner,"self.targets.publish(back);self.front=Some(receipt);self.sequence=seq;inc(&mut self.counters.complete);\n  match mode{RenderMode::FloatCache=>inc(&mut self.counters.cache_frames),RenderMode::Diagnostic=>inc(&mut self.counters.diagnostic_frames)}","// No private target or front receipt exists. Wrapper publishes acceptance only after real swap.")
 pr.write_text(s+'\nimpl Presenter{\n'+new+inner+'}\ninclude!("direct.rs");\n')
 # Add the exact prior original read-only diagnostic ray to generated base.
 # Used solely for workload, not renderer/payload/pose modifications.
 ring=out/'ray-pinned';subprocess.run([sys.executable,str(D/'section-pose-local-ring'/'prepare.py'),str(ring)],check=True)
 c=(out/'controller.rs').read_text();rc=(ring/'controller.rs').read_text()
 if not rc.startswith(c):raise SystemExit('shared controller mismatch')
 (out/'controller.rs').write_text(rc)
 bs=(ring/'baseline_session.rs').read_text();needle="\nimpl WindowSession<'_>{pub(crate) fn diagnostic_ray"
 if bs.count(needle)!=1:raise SystemExit('ray helper mismatch')
 with (out/'session_scene.rs').open('a')as f:f.write(bs[bs.index(needle):])
 (out/'original.rs').write_bytes((ring/'original.rs').read_bytes())
 for f in R.glob('*.rs'):(out/f.name).write_bytes(f.read_bytes())
if __name__=='__main__':main()
