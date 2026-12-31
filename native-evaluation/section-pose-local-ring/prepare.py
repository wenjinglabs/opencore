#!/usr/bin/env python3
"""Pinned actual multi-Y owner/pose/controller; only scratch additions."""
import argparse,hashlib,json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent;P=D/'section-window-pose-3d';S=D/'original-scene-service-3d'
PINS={
 P/'prepare.py':'51a23ee6224377e918fed47eaffb0c71b8725e3038a4cc47d28e4babdcbbc0f6',
 P/'session.rs':'90819d8ea7d3762014c32ea5a45c777e4f986d8ff7921d624da602a93b471b5e',
 P/'pose_gate.rs':'d3b6db7bb435a83c15a5225b03cd418eeff89fc99625252c47ef36357ed9e4a7',
 P/'verify.rs':'813910194cc71894a7bf85b11e0c889e0622a843e70ed21dee16b383149105a4',
 S/'original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',
 D/'signed-section-game/controller.rs':'0bc0a874be335467216507da23de2d498571165ba14ede04a6179f7f7dc0636c',
 D/'section-controller-3d/adapter.rs':'8c5c948936517e595d1273f39c534a361f37a0c21bcf6039cbe39890c90bfddd',
}
def change(s,a,b):
 if s.count(a)!=1:raise SystemExit('approved source anchor mismatch')
 return s.replace(a,b)
def append(p,s):
 with p.open('a')as f:f.write(s)
def main():
 a=argparse.ArgumentParser();a.add_argument('directory',type=Path);out=a.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source pin mismatch')
 subprocess.run([sys.executable,str(P/'prepare.py'),str(out)],check=True)
 append(out/'owner.rs','\n#[path='+json.dumps(str(R/'ring.rs'))+']mod ring;pub(crate) use ring::LocalRing;\n')
 append(out/'budget.rs','\n#[path='+json.dumps(str(R/'budget_ring.rs'))+']mod ring_budget;\n')
 append(out/'controller.rs','\n// Exact read-only study diagnostics (original ray algorithm).\npub(crate) fn diagnostic_ray(w:&impl PlayWorld,o:Vec3,d:Vec3,reach:f32)->Option<(Cell,Option<Cell>)>{raycast(w,o,d,reach).map(|h|(h.block,h.before))}\n')
 base=(P/'session.rs').read_text()
 # Baseline adds only cfg-gated count instrumentation and diagnostic method.
 marker='#[inline]fn cell(&self,c:Cell)->CellKind{'
 base=change(base,marker,marker+'\n        #[cfg(lookup_counts)]crate::note_cell(self.frame.global_cell(c).is_some());')
 diag='\nimpl WindowSession<\'_>{pub(crate) fn diagnostic_ray(&self,o:Vec3,d:Vec3,reach:f32)->Option<(Cell,Option<Cell>)>{controller::diagnostic_ray(&self.game.world,o,d,reach)}}\n'
 (out/'baseline_session.rs').write_text(base+diag)
 # Candidate keeps exact transition/error semantics and controller; only
 # per-cell raw resolver and geometry map init/committed-frame refresh differ.
 s=base
 i=s.index('#[derive(Clone,Copy,Debug,PartialEq,Eq)]\npub enum TransitionError')
 j=s.index('#[derive(Clone,Copy)]\nstruct MovePlan')
 s=s[:i]+'type TR<T>=Result<T,TransitionError>;\n'+s[j:]
 s=change(s,"struct OwnedWorld<'r>{owner:BudgetedOwner<'r>,frame:LocalFrame,policy:Policy}","struct OwnedWorld<'r>{owner:BudgetedOwner<'r>,frame:LocalFrame,policy:Policy,ring:crate::owner::LocalRing}")
 s=change(s,'let Some([x,y,z])=self.frame.global_cell(c)else{return CellKind::Barrier};\n        match self.owner.committed_block_for_pose(x,y,z)','match self.owner.committed_local_for_pose(&self.ring,c)')
 s=change(s,'let game=Game::from_validated_pose(OwnedWorld{owner,frame,policy},(),local)','let ring=owner.ring_for_pose();\n        let game=Game::from_validated_pose(OwnedWorld{owner,frame,policy,ring},(),local)')
 s=change(s,'self.game.world.frame=p.frame;','self.game.world.ring=self.game.world.owner.ring_for_pose();\n        self.game.world.frame=p.frame;')
 s=(s+diag).replace('WindowSession','RingWindowSession')
 (out/'ring_session.rs').write_text(s)
 adapter=(out/'adapter.rs').read_text()
 adapter=change(adapter,'#[path='+json.dumps(str(P/'session.rs'))+']mod transition;','#[path="baseline_session.rs"]mod transition;')
 adapter+='\n#[path="ring_session.rs"]mod ring_session;pub use ring_session::RingWindowSession;\n'
 (out/'adapter.rs').write_text(adapter)
 original=(S/'original.rs').read_text()
 diagnostic='\nimpl OriginalSession<\'_>{pub(crate) fn diagnostic_ray(&self,o:[f32;3],d:[f32;3],reach:f32)->Option<([i32;3],Option<[i32;3]>)>{self.session.diagnostic_ray(o,d,reach)}}\n'
 (out/'original.rs').write_text(original+diagnostic)
 (out/'ring_original.rs').write_text((original+diagnostic).replace('WindowSession','RingWindowSession').replace('OriginalSession','RingOriginalSession'))
 for f in ('study.rs','tests.rs','workload.rs','probe.rs','counts.rs','alloc_probe.rs'):
  if (R/f).exists():(out/("study_tests.rs" if f=="tests.rs" else f)).write_bytes((R/f).read_bytes())
if __name__=='__main__':main()
