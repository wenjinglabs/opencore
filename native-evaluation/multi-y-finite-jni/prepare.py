#!/usr/bin/env python3
"""Exact reviewed D224 ownership/accepted-swap route adapted for NWP2."""
from pathlib import Path
import hashlib,sys,subprocess,shutil
h=Path(__file__).resolve().parent;root=h.parent;dur=root/'multi-y-finite-durable';prev=root/'multi-y-editable-jni'
present=root/'original-scene-egl-present'
def check(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit(f'source pin mismatch {p}')
def manifest(p,d):
 check(p/'results/SHA256SUMS',d)
 for line in (p/'results/SHA256SUMS').read_text().splitlines():
  digest,f=line.split(maxsplit=1);check(p/f,digest)
manifest(dur,'2c837670b963b18b1a0bcd59073342013c884e80ea0c33426c2d9c05786756ac')
manifest(prev,'4ab248598e5852864254bb84f2e2cbaa7c6510f5a2951504bfbd437b88f6df75')
pins={'prepare.py':'03ac17cc00d4923e0e673996d6dc90c2501d7d27706f6b71329a37c8addbf560','default-present.rs':'0fcc797a82cdf1b52aa9947ef2b9658210680e95761dce6b8a69f84ce263826a','service-present.rs':'51c511b2ac33551ed58971d7b67b0c3292363abffbdd8313bd478605a185d2e7'}
for f,d in pins.items():check(present/f,d)
out=Path(sys.argv[1]).resolve();subprocess.run([sys.executable,str(dur/'prepare.py'),str(out)],check=True)
for line in (dur/'results/generated.sha256').read_text().splitlines():
 dig,f=line.split(maxsplit=1);check(out/f,dig)
render=out.parent/'approved-present-source';subprocess.run([sys.executable,str(present/'prepare.py'),str(render)],check=True)
for f in ('presenter.rs','packed_gl.rs','transfer.rs','default-present.rs'):shutil.copyfile(render/f,out/f)
# EXACT reviewed edit-time actual default surface gate, no weaker checks.
with (out/'default-present.rs').open('a') as f:f.write('\n'+(prev/'native/edit-surface.rs').read_text())
def once(s,a,b):
 if s.count(a)!=1:raise SystemExit('pinned source context mismatch '+a)
 return s.replace(a,b)
# Host-only actual store checkpoint injection. Normal ARM contains none.
for name in ('pair_store.rs','pair_durable.rs'):
 p=out/name;s=p.read_text()
 if name=='pair_store.rs':
  for a,b,count in [('#[cfg(test)]fault:','#[cfg(any(test,scene_edit_jni_test))]fault:',2),('#[cfg(test)]pub(crate) fn inject','#[cfg(any(test,scene_edit_jni_test))]pub(crate) fn inject',1),('#[cfg(test)]if let Some((phase,exit))','#[cfg(any(test,scene_edit_jni_test))]if let Some((phase,exit))',1)]:
   assert s.count(a)==count,a;s=s.replace(a,b)
 else:s=once(s,'#[cfg(test)]pub(crate) fn inject_store','#[cfg(any(test,scene_edit_jni_test))]pub(crate) fn inject_store')
 p.write_text(s)
# Same D224 renderer/GL generation/lease/accepted swap/retirement code,
# adapt narrow CPU facade, finite action and immutable report extension.
s=(prev/'native/bridge.rs').read_text()
s=once(s,'durable::{Durable,Error as DError,Block,Info as DInfo,Reconcile,SaveReceipt}', 'facade::{Durable,Info as DInfo,SaveReceipt,Action,Stock},pair_durable::{Error as DError,Block,Reconcile,DiscardToken}')
s=once(s,'store::{Error as StoreError,Status}', 'pair_store::{Error as StoreError,Status}')
s=once(s,'pub(crate) const INFO_LEN:usize=224;','pub(crate) const INFO_LEN:usize=256;')
s=once(s,'const WORLD:[u8;16]=*b"OpenCore-SWD2-3D";','const WORLD:[u8;16]=*b"OpenCore-NWP2-3D";')
# Exact finite refusal codes for stock, foreign/unsupported, no-room etc.
a=s.index('fn de(e:DError)->i32');b=s.index('fn eg(',a)
s=s[:a]+'''const STOCK:i32=-26;const FULL:i32=-27;const ITEM:i32=-28;
fn de(e:DError)->i32{match e{
 DError::Finite(e)=>match e{
  crate::finite::Error::Stale=>STALE,crate::finite::Error::Pending=>PENDING,crate::finite::Error::Dirty=>DIRTY,
  crate::finite::Error::Generation=>INTERNAL,crate::finite::Error::Scene(e)=>es(e),
  crate::finite::Error::Edit(e)=>match e{EditSceneError::Scene(e)=>es(e),EditSceneError::Delta(e)=>edelta(e),EditSceneError::Edit(e)=>ee(e)},
  crate::finite::Error::Delta(e)=>edelta(e),crate::finite::Error::Pair(e)=>match e{
   crate::pair::Error::PackMismatch|crate::pair::Error::Policy|crate::pair::Error::UnknownItem|crate::pair::Error::UnsupportedItem=>ITEM,
   crate::pair::Error::Allocation=>BUDGET,crate::pair::Error::Delta(e)=>edelta(e),
   _=>STORE_RECOVERY,
  },
  crate::finite::Error::Inventory(e)=>match e{crate::crafting::Error::Insufficient=>STOCK,crate::crafting::Error::NoRoom=>FULL,_=>ITEM},
 },
 DError::Pair(_)=>STORE_RECOVERY,DError::Adapter(crate::pair_filesdir::AdapterError::Store(e))=>estr(e),DError::Adapter(_)=>STORE_IO,DError::Store(e)=>estr(e),DError::Stale=>STALE,DError::Busy=>PENDING,DError::Blocked=>BLOCKED,DError::Readback=>STORE_RECOVERY,DError::Confirm=>CONFIRM,DError::Invariant=>INTERNAL,
}}
'''+s[b:]
s=once(s,'after_live:u64,receipt:Option<EditReceipt>}', 'after_live:u64,receipt:Option<EditReceipt>,stock_before:Stock,stock_after:Stock,before_delta:u64,after_delta:u64,craft:Option<(u8,u16)>}')
s=once(s,'block:Option<Block>,owner:u64}', 'block:Option<Block>,owner:u64,actual:DiscardToken}')
s=once(s,'selected:1,selection:1','selected:7,selection:1')
a=s.index('pub(crate) fn select(');b=s.index('pub(crate) fn begin(',a);s=s[:a]+s[b:]
s=once(s,'pub(crate) fn edit(', 'pub(crate) fn apply(')
s=once(s,'if !(1..=7).contains(&mat)||![1,2].contains(&action){return Err(BAD)}','if mat!=7||![1,2,3].contains(&action){return Err(BAD)}')
s=once(s,'if now.live>=i64::MAX as u64||now.scene>=i64::MAX as u64{return Err(INTERNAL)}','if now.live>=i64::MAX as u64||now.scene>=i64::MAX as u64||a.game.info().delta_revision>=i64::MAX as u64{return Err(INTERNAL)}')
a=s.index('  let prior=a.game.info();let serial=');b=s.index('  if rc<0{Err(rc)}else{Ok(rc)}',a)
s=s[:a]+'''  let prior=a.game.info();let before_epoch=a.game.game().epoch();let sb=a.game.stock().map_err(de)?;let serial=a.attempts.checked_add(1).ok_or(INTERNAL)?;
  // Consume exact current accepted frame even on actual craft/placement
  // failure, insufficient stock, miss or owner budget refusal.
  invalidate(a);a.attempts=serial;
  let result=a.game.apply(now.scene,now.live,action as u32);
  let after=a.game.info();let sa=match a.game.stock(){Ok(s)=>s,Err(_)=>{uncertain(a,gl);a.last_attempt=None;return Err(INTERNAL)}};
  let (rc,receipt,craft)=match result{Ok(Action::Ray(x))=>(OK,Some(x),None),Ok(Action::Craft{output,consumed})=>(OK,None,Some((output,consumed))),Ok(Action::Miss)=>(DONE,None,None),Err(e)=>(de(e),None,None)};
  let durable_same=after.operation==prior.operation&&after.saved==prior.saved&&after.saved_delta==prior.saved_delta&&after.prior_revision==prior.prior_revision&&after.prior_digest==prior.prior_digest&&after.blocked==prior.blocked&&after.candidate==prior.candidate&&after.lease==prior.lease;
  let valid=durable_same&&sa.slots==sb.slots&&if let Some(x)=receipt{
    after.scene_revision==now.scene+1&&after.live==now.live+1&&after.delta_revision==prior.delta_revision+1&&x.delta_revision==after.delta_revision&&x.stamp.owner_id==after.lease&&x.stamp.dirty&&x.stamp.key==crate::owner::Key{x:x.key.x,y:x.key.y,z:x.key.z}&&a.game.game().entry(x.stamp.key)==Some(x.stamp)&&x.before<=7&&x.after<=7&&x.before!=x.after&&
    if action==1{x.after==0&&sa==sb}else{action==2&&x.before==0&&x.after==7&&sb.amber.checked_sub(1)==Some(sa.amber)&&sa.slate==sb.slate&&sb.revision.checked_add(1)==Some(sa.revision)}
  }else if let Some((output,consumed))=craft{
    action==3&&(output,consumed)==(1,2)&&after.scene_revision==now.scene&&after.live==now.live+1&&after.delta_revision==prior.delta_revision&&a.game.game().epoch()==before_epoch&&
    sb.slate.checked_sub(2)==Some(sa.slate)&&sb.amber.checked_add(1)==Some(sa.amber)&&sb.revision.checked_add(1)==Some(sa.revision)
  }else{after.scene_revision==now.scene&&after.live==now.live&&after.delta_revision==prior.delta_revision&&sa==sb&&a.game.game().epoch()==before_epoch};
  if !valid{uncertain(a,gl);a.last_attempt=None;return Err(INTERNAL)}
  a.last_attempt=Some(Attempt{serial,action,result:rc,auth:au,after_scene:after.scene_revision,after_live:after.live,receipt,stock_before:sb,stock_after:sa,before_delta:prior.delta_revision,after_delta:after.delta_revision,craft});
'''+s[b:]
s=once(s,'a.consent=Some(Consent{serial,h:horizon,epoch:a.game.game().epoch(),saved:i.saved,block:i.blocked,owner:i.lease});', 'let actual=a.game.prepare_discard(horizon.live,horizon.op).map_err(de)?;a.consent=Some(Consent{serial,h:horizon,epoch:a.game.game().epoch(),saved:i.saved,block:i.blocked,owner:i.lease,actual});')
s=once(s,'a.consent=None;if !confirmed{return Err(CONFIRM)}\n let a=state.active.take().ok_or(INTERNAL)?;\n match a.game.abandon(true,c.h.live,c.h.op)', 'a.consent=None;\n let a=state.active.take().ok_or(INTERNAL)?;\n match a.game.confirm_discard(c.actual,confirmed)')
# Distinct schema: base metadata still same indices, but pair generation
# replaces old SWD2 live/saved fields; appended delta/stock typed report.
s=once(s,'copy_from_slice(&[2,s,a.active_g','copy_from_slice(&[3,s,a.active_g')
s=once(s,'v[132..142].copy_from_slice(&[1,','v[132..142].copy_from_slice(&[2,')
s=once(s,' Ok(v)\n}\npub(crate) fn status(',''' let si=a.game.stock().map_err(de)?;v[224..233].copy_from_slice(&[1,q(i.delta_revision)?,q(i.saved_delta)?,q(si.revision)?,si.slots as i64,si.amber.into(),si.slate.into(),1,7]);
 let p=crate::facade::pack().map_err(de)?;v[233..237].copy_from_slice(&longs(p.fingerprint()));v[237..241].copy_from_slice(&longs(p.registry().fingerprint()));
 if let Some(x)=a.last_attempt{
  let b=x.stock_before;let c=x.stock_after;let craft=x.craft;
  v[241..253].copy_from_slice(&[1,b.amber.into(),b.slate.into(),q(b.revision)?,c.amber.into(),c.slate.into(),q(c.revision)?,q(x.after_delta)?,i64::from(craft.is_some()),craft.map_or(0,|c|c.0.into()),craft.map_or(0,|c|c.1.into()),q(x.before_delta)?]);
 }
 Ok(v)
}
pub(crate) fn status(''')
(out/'bridge.rs').write_text(s)
# Preserve C/JNI contract shape but distinct symbols, explicit Craft method
# with one fixed recipe ID, strict Edit only actions1/2; F256 schema.
s=(prev/'native/abi.rs').read_text().replace('es3_','fs3_')
s=once(s,'#[unsafe(no_mangle)]pub extern "C" fn fs3_select(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,m:i32)->i32{b::status(||b::select(s,g,r,d,o,sel,m))}',
'''#[unsafe(no_mangle)]pub extern "C" fn fs3_craft(s:i64,g:i64,r:i64,d:i64,o:i64,sel:i64,recipe:i32,front:i64,route:i64,swap:i64,attempt:i64)->i32{
 if recipe!=1{return b::BAD}b::value(||b::apply(s,g,r,d,o,sel,7,front,route,swap,attempt,3))
}''')
s=once(s,'b::value(||b::edit(s,g,r,d,o,sel,m,front,route,swap,attempt,action))','if ![1,2].contains(&action){return b::BAD}b::value(||b::apply(s,g,r,d,o,sel,m,front,route,swap,attempt,action))')
(out/'abi.rs').write_text(s)
s=(prev/'native/jni.c').read_text().replace('EditableScene3DPreview','FiniteScene3DPreview').replace('EditableScene3DHostEgl','FiniteScene3DHostEgl').replace('nativeEditable3D','nativeFinite3D').replace('es3_','fs3_').replace('#define INFO 224','#define INFO 256')
s=once(s,'extern int32_t fs3_select(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int32_t);','extern int32_t fs3_craft(int64_t,int64_t,int64_t,int64_t,int64_t,int64_t,int32_t,int64_t,int64_t,int64_t,int64_t);')
s=once(s,'JNIEXPORT jint JNICALL J(nativeFinite3DSelect)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jlong sel,jint mat){UNUSED;return fs3_select(s,g,r,d,o,sel,mat);}',
'''JNIEXPORT jint JNICALL J(nativeFinite3DCraft)(JNIEnv*e,jclass c,jlong s,jlong g,jlong r,jlong d,jlong o,jlong sel,jint recipe,jlong front,jlong route,jlong swap,jlong attempt){UNUSED;return fs3_craft(s,g,r,d,o,sel,recipe,front,route,swap,attempt);}''')
(out/'jni.c').write_text(s)
s=(prev/'native/lib.rs').read_text()
s=once(s,'mod original;mod presenter;mod delta;mod generator;mod durable;mod filesdir;mod store;mod digest;',
'''mod original;mod presenter;mod delta;mod generator;mod digest;
#[path="native-mod-manifest/manifest.rs"]mod manifest;
#[path="native-mod-crafting/crafting.rs"]mod crafting;
mod pair;mod finite;mod pair_store;mod pair_filesdir;mod pair_durable;mod facade;''')
(out/'lib.rs').write_text(s)
shutil.copyfile(h/'native/facade.rs',out/'facade.rs')
# Same primary host fixture context and independent actual EGL C helpers,
# only JNI owner/class renamed to keep separate symbols (not production).
(out/'tests').mkdir()
shutil.copyfile(prev/'tests/android/content/Context.java',out/'tests/Context.java')
s=(prev/'tests/egl.c').read_text().replace('EditableScene3DHostEgl','FiniteScene3DHostEgl');(out/'tests/egl.c').write_text(s)
s=(prev/'tests/io/opencore/voxelpreview/EditableScene3DHostEgl.java').read_text().replace('EditableScene3DHostEgl','FiniteScene3DHostEgl').replace('loadLibrary("editable3d")','loadLibrary("finite3d")');(out/'tests/FiniteScene3DHostEgl.java').write_text(s)
s=(prev/'tests/io/opencore/voxelpreview/EditableScene3DPreview.java').read_text().replace('EditableScene3DPreview','FiniteScene3DPreview').replace('nativeEditable3D','nativeFinite3D').replace('loadLibrary("editable3d")','loadLibrary("finite3d")')
s=once(s,'static native int nativeFinite3DSelect(long s,long g,long r,long d,long o,long selection,int material);','static native int nativeFinite3DCraft(long s,long g,long r,long d,long o,long selection,int recipe,long front,long route,long swap,long attempt);')
(out/'tests/FiniteScene3DPreview.java').write_text(s)
