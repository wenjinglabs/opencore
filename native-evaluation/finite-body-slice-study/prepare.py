#!/usr/bin/env python3
"""Pinned actual F256 engine core; isolated exact committed same-section body check.
A baseline, B single-section, C bounded grouped seams, P attribution-only baseline; no production change."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
here=Path(__file__).resolve().parent;root=here.parent;base=root/'multi-y-finite-pack'
pins={base/'prepare.py':'1d2d4dec99cfe2ce2c6141f9fb8c3561f62d7a6399f8120d5a07b2bd05f4f7e3',base/'results/generated.sha256':'838a0d3e6fff5203ffd9b36b80ed5226032c8cbfeb29dadbc4575c3ef688c912',root/'multi-y-finite-jni/prepare.py':'784e48190386c55afd3582e9bafa8a181e117648d5f47b1d2f896b651d935cac',root/'streaming-edit-bridge/controller.rs':'c57564e82e56422dbfc7c8b3e2ba2a0928b14e72889b49831302a79e1006613d'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','B','C','P');assert not out.exists()
count=len(sys.argv)==4 and sys.argv[3]=='--counts';assert len(sys.argv)==3 or count;assert not count or v!='P'
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
def rep(s,a,b):assert s.count(a)==1,a[:160];return s.replace(a,b)
p=out/'controller.rs';s=p.read_text()
collide='''    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                if solid(w, [x,y,z]) {return true;}
            }
        }
    }
    false'''
contact='''    // Same original cell bounds/order and same solid() predicate.
    for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
        if solid(w,[x,y,z]){return true}
    }}}
    false'''
if v in ('B','C'):
 s=rep(s,'    #[inline]fn collision_wall(&self,p:Vec3)->bool{fixed_contact_wall(p)}','''    #[inline]fn collision_wall(&self,p:Vec3)->bool{fixed_contact_wall(p)}
    #[inline]fn collision_box(&self,min:Cell,max:Cell)->bool{collision_box_scalar(self,min,max)}''')
 s=rep(s,collide,'    w.collision_box(min,max)')
 s=rep(s,contact,'    w.collision_box(min,max)')
 s+='''\n/// Same exact scalar fallback order, unchanged default for other worlds.\n#[inline]pub(crate) fn collision_box_scalar<W:PlayWorld+?Sized>(w:&W,min:Cell,max:Cell)->bool{\n    for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{if w.collision_solid([x,y,z]){return true}}}}false\n}\n'''
elif v=='P':
 s=rep(s,collide,'''    crate::prof::begin(min,max,false);
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                if solid(w, [x,y,z]) {crate::prof::end(true);return true;}
            }
        }
    }
    crate::prof::end(false);false''')
 s=rep(s,contact,'''    crate::prof::begin(min,max,true);
    for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{
        if solid(w,[x,y,z]){crate::prof::end(true);return true}
    }}}
    crate::prof::end(false);false''')
p.write_text(s)
p=out/'session_scene.rs';s=p.read_text()
if v in ('B','C'):
 old='    #[inline]fn collision_solid(&self,c:Cell)->bool{self.cell(c)!=CellKind::KnownAir}'
 s=rep(s,old,old+'\n'+(here/('body.inc.rs' if v=='B' else 'body_group.inc.rs')).read_text())
 b=out/'budget.rs';t=b.read_text()+'''
impl<'r> BudgetedOwner<'r>{
    /// Borrow exact current hot cells only; no pending/staged or mutable escape.
    #[inline]pub(crate) fn committed_section_for_body(&self,k:Key)->Option<&[u16;HOT_CELLS]>{self.owner.view_cells(k)}
}
'''
 b.write_text(t)
elif v=='P':
 s=rep(s,'    #[inline]fn collision_solid(&self,c:Cell)->bool{self.cell(c)!=CellKind::KnownAir}','    #[inline]fn collision_solid(&self,c:Cell)->bool{crate::prof::cell();self.cell(c)!=CellKind::KnownAir}')
# Narrow diagnostic/test accessor, no new mutable world API.
body='self.game.world.collision_box(min,max)' if v in ('B','C') else '''{for x in min[0]..=max[0]{for y in min[1]..=max[1]{for z in min[2]..=max[2]{if self.game.world.collision_solid([x,y,z]){return true}}}}false}'''
s+=f"\nimpl WindowSession<'_>{{pub(crate) fn study_collision_box(&self,min:Cell,max:Cell)->bool{{{body}}}}}\n"
if count:
 s=rep(s,'        match self.owner.committed_block_for_pose(x,y,z){Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}', '''        let raw=self.owner.committed_block_for_pose(x,y,z);crate::counts::lookup(raw.is_some());if raw.is_some(){crate::counts::raw();}
        match raw{Some(v)=>self.policy.classify(v),None=>CellKind::Barrier}''')
 if v in ('B','C'):
  n=1 if v=='B'else 2
  a='let Some(raw)=self.owner.committed_section_for_body(k)else{return true};'
  assert s.count(a)==n
  s=s.replace(a,'let slice=self.owner.committed_section_for_body(k);crate::counts::lookup(slice.is_some());let Some(raw)=slice else{return true};')
  a='if raw[x+16*z+256*y]!=self.policy.air{return true}'
  assert s.count(a)==n;s=s.replace(a,'crate::counts::raw();if raw[x+16*z+256*y]!=self.policy.air{return true}')
p.write_text(s)
for f in here.glob('*.rs'):
 if not f.name.endswith('.inc.rs'):shutil.copyfile(f,out/f.name)
