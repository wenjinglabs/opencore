#!/usr/bin/env python3
"""Pinned actual 3D owner/budget + exact original controller; append only."""
import argparse,hashlib,json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent
B=D/'section-stream-budget-3d';A=D/'section-controller-3d'
PINS={
 B/'prepare.py':'80396ab0c39b2f9e3af549b25179f87908c8fb781136295dc5cfc5ada6d57553',
 B/'budget.rs':'16fb9af3f00ae7ae8d0ac8704c4c5f857d7ea1b11cbcd870624ec945f08edb68',
 B/'tests.rs':'048a2b76273f0f428a96a726b9414d8b18abfc8bde16235d2adbaa762a82ea4e',
 A/'adapter.rs':'8c5c948936517e595d1273f39c534a361f37a0c21bcf6039cbe39890c90bfddd',
 D/'signed-section-game/controller.rs':'0bc0a874be335467216507da23de2d498571165ba14ede04a6179f7f7dc0636c',
 D/'voxel-opt/native/world.rs':'cff8557184b240e499ba461b2d34d0114e76f523f8f42ca90a040d9707dbf926',
}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
 subprocess.run([sys.executable,str(B/'prepare.py'),str(out)],check=True)
 # Redirect exact generated module path to a byte-identical scratch copy
 # with narrow child extension appended, no edits to frozen source.
 owner=out/'owner.rs';s=owner.read_text()
 old='#[path='+json.dumps(str(B/'budget.rs'))+']mod budget;'
 new='#[path='+json.dumps(str(out/'budget.rs'))+']mod budget;'
 if s.count(old)!=1:raise SystemExit('budget module include mismatch')
 owner.write_text(s.replace(old,new)+'\npub(crate) use budget::BodyError;\n')
 (out/'budget.rs').write_bytes((B/'budget.rs').read_bytes()+
   ('\n#[path='+json.dumps(str(R/'pose_gate.rs'))+']mod pose_gate;\npub(crate) use pose_gate::BodyError;\n').encode())
 (out/'tests.rs').write_bytes((B/'tests.rs').read_bytes())
 (out/'adapter.rs').write_bytes((A/'adapter.rs').read_bytes()+
   ('\n#[path='+json.dumps(str(R/'session.rs'))+']mod transition;\npub use transition::*;\n').encode())
 for src,dest in ((D/'signed-section-game/controller.rs','controller.rs'),(D/'voxel-opt/native/world.rs','world.rs'),(R/'verify.rs','verify.rs')):
  (out/dest).write_bytes(src.read_bytes())
if __name__=='__main__':main()
