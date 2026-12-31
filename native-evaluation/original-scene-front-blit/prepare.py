#!/usr/bin/env python3
"""Exact frozen scene service + isolated explicitly bound front-copy extension."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
R=Path(__file__).resolve().parent; BASE=R.parent/'original-scene-service-3d'
PINS={'prepare.py':'b0f2b58bd33875b8ea172e24dc306f02862f8131d748d237e2a8aa30c44da814','original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f','presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d','service.rs':'51a5868aaa6fd2969c00f99c26bd19c19dd5341bec926dba93ba19c8a22e832e'}
if len(sys.argv)!=2:raise SystemExit('usage: prepare.py NEW_OUTDIR')
for f,h in PINS.items():
 if hashlib.sha256((BASE/f).read_bytes()).hexdigest()!=h:raise SystemExit('pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(BASE/'prepare.py'),str(out)],check=True)
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('patch context mismatch '+a)
 return s.replace(a,b)
# Only in generated copy: explicit caller lifecycle id and last actual draw
# success flag. No base rendering/geometry/owner path changed. Failed draw or
# renderer reset requires complete new front before transfer eligibility.
p=out/'presenter.rs';s=p.read_text();s=once(s,'fault:bool,cleanup_uncertain:bool,closed:bool,','fault:bool,cleanup_uncertain:bool,closed:bool,copy_context:Option<u64>,copy_ready:bool,copy_fault:bool,#[cfg(service_fault)]copy_inject:bool,')
s=once(s,'fault:false,cleanup_uncertain:false,closed:false,','fault:false,cleanup_uncertain:false,closed:false,copy_context:None,copy_ready:false,copy_fault:false,#[cfg(service_fault)]copy_inject:false,')
s=once(s,'inc(&mut self.counters.attempts);let result=self.draw_inner(s);','self.copy_ready=false;inc(&mut self.counters.attempts);let result=self.draw_inner(s);self.copy_ready=result.is_ok();')
s=once(s,'pub fn reset_renderer(&mut self)->R<()>{\n  if self.closed','pub fn reset_renderer(&mut self)->R<()>{\n  self.copy_ready=false;if self.closed')
s=once(s,'pub fn close(&mut self)->R<()>{\n  if self.closed','pub fn close(&mut self)->R<()>{\n  self.copy_ready=false;if self.closed')
p.write_text(s+'\ninclude!("transfer.rs");\n')
p=out/'service.rs';p.write_text(p.read_text()+'\ninclude!("service-transfer.rs");\n')
p=out/'packed_gl.rs';p.write_text(p.read_text()+'\nimpl ContextToken{pub(crate) fn transfer_id(&self)->u64{self.id} pub(crate) fn transfer_current(&self)->bool{owner()==Some(self.context)}}\n')
for f in R.glob('*.rs'):shutil.copyfile(f,out/f.name)
