#!/usr/bin/env python3
"""Pinned original A and isolated Q explicit look-only route, no step_shared edit."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
here=Path(__file__).resolve().parent;base=here.parent/'finite-control-math-study'
pins={base/'results/SHA256SUMS':'06595184adcd72aad91c1df0d9a3ecb7efb0a4db5aa890ea6589be5196cf0a6f',
      base/'prepare.py':'425defa559a727f8a1786e6bddfc7b555e89fbc9eab05f8cbf118f631d8fb675'}
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,str(p)
subprocess.run(['sha256sum','--status','-c','results/SHA256SUMS'],cwd=base,check=True)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','Q') and len(sys.argv)==3
subprocess.run([sys.executable,str(base/'prepare.py'),str(out),'A'],check=True)
def rep(s,a,b):assert s.count(a)==1,a[:100];return s.replace(a,b)
if v=='Q':
 p=out/'controller.rs';s=p.read_text()
 # Keep original step_shared (including entire legacy path) byte-identical.
 # Generate camera-only helper using exact existing angle assignments.
 start=s.index('    pub fn step_shared(');end=s.index('    // Exact original ray/action gate',start);old_step=s[start:end]
 a='''        self.yaw=(self.yaw+finite(look_x).clamp(-3.142,3.142)).rem_euclid(std::f32::consts::TAU);
        self.pitch=(self.pitch-finite(look_y).clamp(-3.142,3.142)).clamp(-1.54,1.54);'''
 assert old_step.count(a)==1 and s.count(a)==1
 helper='''    /// Explicit look API only: mechanically same two angle assignments
    /// as step_shared; original movement and legacy paths are unchanged.
    #[inline]pub(crate) fn camera_angles_only(&mut self,look_x:f32,look_y:f32){
'''+a+'''
    }

'''
 insert=s.index('    // Forward and strafe are normalized controls');assert insert<start
 s=s[:insert]+helper+s[insert:]
 assert old_step in s
 p.write_text(s)
 p=out/'session_scene.rs';s=p.read_text();a='''    /// Explicit current-window teleport without owner mutation, only if'''
 new='''    /// Explicit camera look only, same pending gate as zero-dt step.
    pub(crate) fn camera_look_current(&mut self,lx:f32,ly:f32)->TR<()>{
        if self.pending.is_some(){return Err(TransitionError::Pending)}
        self.game.camera_angles_only(lx,ly);Ok(())
    }
'''
 s=rep(s,a,new+a);p.write_text(s)
 p=out/'original.rs';s=p.read_text();a='    pub fn look(&mut self,yaw_delta:f32,pitch_delta:f32)->R<()>{self.advance(0.,0.,0.,yaw_delta,pitch_delta,false,1)}'
 # Match old advance gate/commit exactly; kind==1, jump==false.
 old='''        if self.pending.is_some(){return self.refused(SessionError::Pending)}
        let next=match self.fresh_revision(){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if let Err(e)=self.session.step(dt,s,f,lx,ly,jump){return self.refused(e.into())}
        self.revision=next;count(&mut self.counters.steps);
        if kind==1{count(&mut self.counters.look_requests)}if jump{count(&mut self.counters.jump_requests)}
        Ok(())'''
 assert s.count(old)==1
 new='''    pub fn look(&mut self,yaw_delta:f32,pitch_delta:f32)->R<()>{
        if self.pending.is_some(){return self.refused(SessionError::Pending)}
        let next=match self.fresh_revision(){Ok(v)=>v,Err(e)=>return self.refused(e)};
        if let Err(e)=self.session.camera_look_current(yaw_delta,pitch_delta){return self.refused(e.into())}
        self.revision=next;count(&mut self.counters.steps);
        count(&mut self.counters.look_requests);Ok(())
    }'''
 s=rep(s,a,new);p.write_text(s)
# Same test-only fault injection in A/Q; unavailable in normal builds.
# No foreign caller or unchecked production mutation path.
p=out/'session_scene.rs';p.write_text(p.read_text()+'''
#[cfg(camera_oracle)]impl WindowSession<'_>{
 pub(crate) fn camera_oracle_pose(&mut self,p:Vec3,yaw:f32,pitch:f32){self.game.position=p;self.game.yaw=yaw;self.game.pitch=pitch;}
}
''')
p=out/'original.rs';p.write_text(p.read_text()+'''
#[cfg(camera_oracle)]impl OriginalSession<'_>{
 pub(crate) fn camera_oracle_pose(&mut self,p:[f32;3],yaw:f32,pitch:f32){self.session.camera_oracle_pose(p,yaw,pitch);}
 pub(crate) fn camera_oracle_revision(&mut self,r:u64){self.revision=r;}
 pub(crate) fn camera_oracle_counters(&mut self,c:Counters){self.counters=c;}
}
''')
for f in here.glob('*.rs'):shutil.copyfile(f,out/f.name)
