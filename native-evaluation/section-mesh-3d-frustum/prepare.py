#!/usr/bin/env python3
"""Pinned real WindowSession/min anchor + original 3D mesh/cache, draw-only additions."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
R=Path(__file__).resolve().parent; D=R.parent; BASE=D/'section-scene-transition-3d'
PINS={'section-scene-transition-3d/prepare.py':'49244adc13b034039f01334462788c915784a2eafc9b3ef61909012fbdb6e908','section-scene-transition-3d/scene_view.rs':'611bf644ad1b5710399848e054b0f8e7b3d6eece4bf380e9b99460bde3062b13','section-scene-transition-3d/scene_budget.rs':'a774e80c195117cd5f97a0ed58810c088884a6cc2b848478cda157fb77d1335f','section-mesh-3d/diagnostic.rs':'f14dcf819653a04ad170f40c93c065057c50c15f383fa3b0cda2086cb32b0bdb','section-mesh-3d-cache/cache.rs':'4dfe72bc2223ef46fbd3ab45ac72ff8254862513df6dbbc8df94cd944dc673c9','streaming-frustum-study/frustum.rs':'dd3434ab367d691d009809aa271715a73c0052b62a326bedf0a7ea1597b4be76'}
if len(sys.argv)!=2:raise SystemExit('usage: prepare.py NEW_OUTDIR')
for f,h in PINS.items():
 if hashlib.sha256((D/f).read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(BASE/'prepare.py'),str(out)],check=True)
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('patch context mismatch '+a)
 return s.replace(a,b)
# Clone the exact draw methods, leave original methods unchanged. Replace only
# optional conservative section classification and glDraw call/counters;
# original complete validation/build/upload/cache publication stays byte exact.
path=out/'diagnostic.rs';s=path.read_text();method=s[s.index('    pub fn draw('):s.index('    pub fn destroy(')]
method=once(method,'pub fn draw(','pub fn draw_frustum(');method=once(method,"Result<Work,&'static str>","Result<crate::frustum3::DiagnosticCullWork,&'static str>")
method=once(method,'let mut work=Work::default();','let mut work=Work::default();\n        let frustum=crate::frustum3::Frustum3::new(m,frame,a);let mut cull=crate::frustum3::Counters::new(frustum.is_some());')
method=once(method,'if self.scratch.is_empty(){continue}','let skip=cull.test(frustum.as_ref(),k,self.scratch.len());\n            if self.scratch.is_empty(){continue}')
method=once(method,'unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);glDrawArrays(TRIANGLES,0,self.scratch.len()as i32);}\n            work.draws+=1;', 'if !skip{unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);glDrawArrays(TRIANGLES,0,self.scratch.len()as i32);}work.draws+=1;}')
method=once(method,'if work.draws==0&&self.logical_vbo>0','if work.upload_bytes==0&&self.logical_vbo>0');method=once(method,'check_gl("frame")?;Ok(work)','check_gl("frame")?;Ok(crate::frustum3::DiagnosticCullWork{work,cull})')
with path.open('a') as f:f.write('\nimpl Diagnostic{\n'+method+'}\n')
path=out/'cache.rs';s=path.read_text();method=s[s.index(' pub fn draw('):s.index(' pub fn destroy(')]
method=once(method,'pub fn draw(','pub fn draw_frustum(');method=once(method,'->CR<CacheWork>','->CR<crate::frustum3::CacheCullWork>')
method=once(method,'let mut w=CacheWork::default();','let mut w=CacheWork::default();let frustum=crate::frustum3::Frustum3::new(m,frame,a);let mut cull=crate::frustum3::Counters::new(frustum.is_some());')
method=once(method,'w.sections+=1;if entry.bytes==0{continue}','w.sections+=1;let skip=cull.test(frustum.as_ref(),key,entry.vertices as usize);if entry.bytes==0{continue}')
method=once(method,'unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);glBindVertexArray(entry.vao);glDrawArrays(TRIANGLES,0,entry.vertices);}w.draws+=1;', 'if !skip{unsafe{glUniform3f(self.offset,off[0],off[1],off[2]);glBindVertexArray(entry.vao);glDrawArrays(TRIANGLES,0,entry.vertices);}w.draws+=1;}')
method=once(method,'Ok(w)\n }','Ok(crate::frustum3::CacheCullWork{work:w,cull})\n }')
with path.open('a') as f:f.write('\nimpl<const PACKED:bool>MeshCache<PACKED>{\n'+method+'}\n')
for f in R.glob('*.rs'):shutil.copyfile(f,out/f.name)
