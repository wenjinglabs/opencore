#!/usr/bin/env python3
"""Generate pinned exact original 3D scene + narrow SWD2 edit/store extension.
No frozen source changes. All generated files live only in an empty scratch tree.
"""
from pathlib import Path
import hashlib,sys,subprocess,shutil,json
h=Path(__file__).resolve().parent;d=h.parent
pins={
 'original-scene-service-3d/prepare.py':'b0f2b58bd33875b8ea172e24dc306f02862f8131d748d237e2a8aa30c44da814',
 'original-scene-service-3d/original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',
 'original-scene-jni-3d/native/host_oracle.rs':'363094bb133767fabb36bc4a6c4278ee6e948bc87b76bacd087ad123d8b84b72',
 'original-scene-service-3d/presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d',
 'section-window-pose-3d/session.rs':'90819d8ea7d3762014c32ea5a45c777e4f986d8ff7921d624da602a93b471b5e',
 'section-controller-3d/adapter.rs':'8c5c948936517e595d1273f39c534a361f37a0c21bcf6039cbe39890c90bfddd',
 'streaming-edit-bridge/controller.rs':'c57564e82e56422dbfc7c8b3e2ba2a0928b14e72889b49831302a79e1006613d',
 'streaming-world-delta/delta.rs':'8b262a8c04313db30cb64659c6e2274cfc869a240cde0c186f35bba7193a6088',
 'streaming-world-delta/prepared.rs':'d763ca0489fd14bf405443eb28ccfeb8a1795e4815a305baaa5b26e33692d0a2',
 'streaming-world-delta-store/src/store.rs':'e882cd0271fbec66e3f8e97043822fea1222f0af526705e6f416efa7ce7a2cab',
 'streaming-world-delta-store/src/store_tests.rs':'3b3d6d4b25ac3a0dac9b51733b4ffffc82a96f91539a78c974c7c63c6f06e7df',
 'streaming-world-delta-filesdir/src/lib.rs':'af8df721eaa01251a80bfe37fdcb9d6f5b8686ed2148535e7f031c815d584121',
 'state-registry-v2/sha256.rs':'c5d788e81fe55f3a2733151b18762f2e61c82df6ba41bb39a2249a6ec8ba3c80',
 'cold-section-codec/crc.rs':'a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9',
}
for f,x in pins.items():
 if hashlib.sha256((d/f).read_bytes()).hexdigest()!=x:raise SystemExit('source pin mismatch '+f)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(d/'original-scene-service-3d/prepare.py'),str(out)],check=True)
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('pinned source context mismatch '+a)
 return s.replace(a,b)
def text(f):return (d/f).read_text()
# Previously reviewed exact action-only extraction; all controller physics unchanged.
shutil.copyfile(d/'streaming-edit-bridge/controller.rs',out/'controller.rs')
# Extract numeric material from exact terrain function, same sole formula
# used for base scene and SWD2 (no second independently handwritten generator).
p=out/'original.rs';s=p.read_text()
start=s.index('    pub fn raw(self,x:i32,y:i32,z:i32)->u16{');end=s.index('    fn cells(self,k:Key',start)
old=s[start:end];body=old.split('->u16{\n',1)[1].rsplit('    }\n',1)[0]
material=body.replace('self.seed','seed').replace('self.ids[id]','id as u8')
assert material!=body and 'self.' not in material
s=once(s,old,'    pub fn raw(self,x:i32,y:i32,z:i32)->u16{self.ids[terrain_material(self.seed,x,y,z)as usize]}\n')
at=s.index('#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct MoveToken')
policy=text('section-controller-3d/adapter.rs').split('pub const ORIGINAL:[&str;8]=[',1)[1].split('];',1)[0]
identity=hashlib.sha256(b'OpenCore-SWD2-original-multi-y-v1; x+16*z+256*y; signed Euclidean section coordinates\0'+policy.encode()+b'\0'+body.encode()).digest()
s=s[:at]+'pub(crate) fn terrain_material(seed:u32,x:i32,y:i32,z:i32)->u8{\n'+material+'}\n'+s[at:]
# Both normal incoming stage and synthetic corrupt-stage test use exact materialization.
needle='let mut cells=[0;HOT_CELLS];self.terrain.cells(key,&mut cells);'
assert s.count(needle)==2
s=s.replace(needle,'let mut cells=[0;HOT_CELLS];if !self.session.overlay_delta(key,&mut cells).map_err(|_|TransitionError::Invariant)?{self.terrain.cells(key,&mut cells);}')
p.write_text(s+'\ninclude!("editable_scene.rs");\n')
(out/'generator_hash.rs').write_text('pub const GENERATOR_FINGERPRINT:[u8;32]=['+','.join(str(i) for i in identity)+'];\n')
# WindowSession owns actual Game and BudgetedOwner, add optional editor
# state only in generated copy. No separate controller or mutable escape.
p=out/'session_scene.rs';s=p.read_text()
s=once(s,"struct OwnedWorld<'r>{owner:BudgetedOwner<'r>,frame:LocalFrame,policy:Policy}","struct OwnedWorld<'r>{owner:BudgetedOwner<'r>,frame:LocalFrame,policy:Policy,editor:Option<EditState>}")
s=once(s,'type Material=();type Error=Fault;','type Material=u8;type Error=EditError;')
s=once(s,'fn remove_block(&mut self,_:i32,_:i32,_:i32)->Result<bool,Fault>{Err(Fault::ReadOnly)}','fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,EditError>{self.edit_owned([x,y,z],0)}')
s=once(s,'fn place_block(&mut self,_:i32,_:i32,_:i32,_:())->Result<bool,Fault>{Err(Fault::ReadOnly)}','fn place_block(&mut self,x:i32,y:i32,z:i32,m:u8)->Result<bool,EditError>{if !(1..=7).contains(&m){return Err(EditError::Material)}self.edit_owned([x,y,z],m)}')
s=once(s,"pub fn new(owner:BudgetedOwner<'r>,local:Vec3)->TR<Self>{","pub fn new(owner:BudgetedOwner<'r>,local:Vec3)->TR<Self>{Self::new_with_delta(owner,local,None)}\n    fn new_with_delta(owner:BudgetedOwner<'r>,local:Vec3,editor:Option<EditState>)->TR<Self>{")
s=once(s,'Game::from_validated_pose(OwnedWorld{owner,frame,policy},(),local)','Game::from_validated_pose(OwnedWorld{owner,frame,policy,editor},1u8,local)')
p.write_text(s+'\ninclude!("editor.rs");\n')
# Exact prepared delta algorithm, new explicitly incompatible SWD2 signed
# section Y and 16-byte canonical entry; old SWD1 tests replaced by multi-Y tests.
s=text('streaming-world-delta/delta.rs');i=s.index('#[cfg(test)]mod tests{');s=s[:i]+s[s.index('#[path="prepared.rs"]mod prepared;',i):]
s=once(s,'#[path="../cold-section-codec/crc.rs"]','#[path="crc-swd2.rs"]')
s=once(s,'const WIRE:usize=12;','const WIRE:usize=16;')
s=once(s,'pub struct Key{pub x:i32,pub z:i32,pub cell:u16}','pub struct Key{pub x:i32,pub y:i32,pub z:i32,pub cell:u16}')
s=once(s,'&&(-MAX_KEY..=MAX_KEY).contains(&self.z)&&','&&(-64..=63).contains(&self.y)&&(-MAX_KEY..=MAX_KEY).contains(&self.z)&&')
s=once(s,'pub fn materialize(&self,x:i32,z:i32,','pub fn materialize(&self,x:i32,y:i32,z:i32,')
s=once(s,'Key{x,z,cell:0}','Key{x,y,z,cell:0}')
s=once(s,'Key{x,z,cell:i as u16}','Key{x,y,z,cell:i as u16}')
s=once(s,'(e.key.x,e.key.z)!=(x,z)','(e.key.x,e.key.y,e.key.z)!=(x,y,z)')
s=once(s,'b"SWD1");out.extend_from_slice(&[1,0,0,0])','b"SWD2");out.extend_from_slice(&[2,0,0,0])')
s=once(s,'&e.key.x.to_le_bytes());out.extend_from_slice(&e.key.z','&e.key.x.to_le_bytes());out.extend_from_slice(&e.key.y.to_le_bytes());out.extend_from_slice(&e.key.z')
s=once(s,'&input[..4]!=b"SWD1"||input[4..8]!=[1,0,0,0]','&input[..4]!=b"SWD2"||input[4..8]!=[2,0,0,0]')
s=once(s,'z:i32::from_le_bytes(b[4..8].try_into().unwrap()),cell:u16::from_le_bytes(b[8..10].try_into().unwrap())},base:b[10],value:b[11]','y:i32::from_le_bytes(b[4..8].try_into().unwrap()),z:i32::from_le_bytes(b[8..12].try_into().unwrap()),cell:u16::from_le_bytes(b[12..14].try_into().unwrap())},base:b[14],value:b[15]')
(out/'delta.rs').write_text(s)
s=text('streaming-world-delta/prepared.rs');s=once(s,'Key{x:(r(&mut rand)%8)as i32-4,z:0,','Key{x:(r(&mut rand)%8)as i32-4,y:(t%5)as i32-2,z:0,')
(out/'prepared.rs').write_text(s)
shutil.copyfile(d/'cold-section-codec/crc.rs',out/'crc-swd2.rs')
# Exact guarded fsync/CAS/recovery machinery with only versioned namespace
# and SWD2 wire maximum. Same old store tests with signed layer in fixture.
s=text('streaming-world-delta-store/src/store.rs')
s=once(s,'streaming-world-delta-v1','streaming-world-delta-v2-3d')
assert s.count('world.swd1')==4;s=s.replace('world.swd1','world.swd2')
s=once(s,'104+12*MAX_ENTRIES+4','104+16*MAX_ENTRIES+4')
(out/'store.rs').write_text(s+'\n'+(h/'store-resync.rs').read_text())
s=text('streaming-world-delta-store/src/store_tests.rs').replace('streaming-world-delta-v1','streaming-world-delta-v2-3d').replace('world.swd1','world.swd2')
s=once(s,'Key{x:(i/CELLS)as i32-2,z:1,','Key{x:-2,y:(i/CELLS)as i32-2,z:1,')
s=once(s,'Key{x:99,z:-9,','Key{x:99,y:-3,z:-9,')
s=once(s,'.wrapping_add(k.z.wrapping_mul(7))','.wrapping_add(k.y.wrapping_mul(13)).wrapping_add(k.z.wrapping_mul(7))')
(out/'store_tests.rs').write_text(s)
s=text('streaming-world-delta-filesdir/src/lib.rs')
assert s.count('opencore-swd-private-v1')==2;s=s.replace('opencore-swd-private-v1','opencore-swd-private-v2-3d')
s=once(s,'#[cfg(test)]mod tests;','')
(out/'filesdir.rs').write_text(s)
for f in ('editor.rs','editable_scene.rs','generator.rs','durable.rs','main.rs','verify.rs','arm.rs'):shutil.copyfile(h/f,out/f)

shutil.copyfile(d/'state-registry-v2/sha256.rs',out/'digest.rs')

shutil.copyfile(d/'original-scene-jni-3d/native/host_oracle.rs',out/'host_oracle.rs')
