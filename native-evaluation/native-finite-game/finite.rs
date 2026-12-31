// SPDX-License-Identifier: Apache-2.0
//! Experimental finite original pack adapter, SAME generic controller.
//! No existing Android UI/JNI/native engine changes or survival claim.
use crate::{game::{Game,PlayWorld},slots::{self,Catalog,Approval,TypedSlots},
    manifest::{self,Pack,BoundItem},crafting::{self,Inventory,Stack},pair::{self,Session,PlacementToken},
    pair_store::{self,PairStore}};
pub const AMBER:&str="native_demo:amber_tile";
pub const SLATE:&str="native_demo:slate_chunk";
const RECIPE:&str="native_demo:make_amber_tile";
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const POLICY:[Approval;2]=[
    Approval{canonical:"native_demo:amber_tile\tfinish=matte",rgb:[230,141,47]},
    Approval{canonical:"native_demo:slate_chunk\tgrade=rough",rgb:[73,91,109]},
];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{
    Manifest(manifest::Error),World(slots::Error),Inventory(crafting::Error),Pair(pair::Error),
    Store(pair_store::Error),Selection,InvalidDemoStock,Dirty,NeedsReopen,
}
type R<T>=Result<T,Error>;
impl From<manifest::Error> for Error{fn from(e:manifest::Error)->Self{Self::Manifest(e)}}
impl From<slots::Error> for Error{fn from(e:slots::Error)->Self{Self::World(e)}}
impl From<crafting::Error> for Error{fn from(e:crafting::Error)->Self{Self::Inventory(e)}}
impl From<pair::Error> for Error{fn from(e:pair::Error)->Self{Self::Pair(e)}}
impl From<pair_store::Error> for Error{fn from(e:pair_store::Error)->Self{Self::Store(e)}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Step{Unchanged,Changed,NoStock}
pub(crate) fn demo_pack()->R<Pack>{Ok(manifest::assemble(&[DEMO])?)}
pub(crate) fn demo_catalog(pack:&Pack)->R<Catalog>{Ok(Catalog::new(pack,&POLICY)?)}
fn item(pack:&Pack,name:&str)->R<BoundItem>{pack.item_by_name(name).ok_or(Error::Selection)}
/// Fixed demo conservation check, only at creation/reopen/list, never
/// on the hot frame. Count BOTH remaining stock and placed custom cubes.
pub(crate) fn validate_demo(pack:&Pack,s:&Session)->R<()>{
    if s.inventory().len()!=4{return Err(Error::InvalidDemoStock)}
    let amber=item(pack,AMBER)?;let slate=item(pack,SLATE)?;
    let cat=s.world().catalog();
    let ar=cat.bind_item(pack,amber)?.raw();let sr=cat.bind_item(pack,slate)?.raw();
    let a=u32::from(s.inventory().total(pack,amber)?)+s.world().cells().iter().filter(|&&x|x==ar).count()as u32;
    let b=u32::from(s.inventory().total(pack,slate)?)+s.world().cells().iter().filter(|&&x|x==sr).count()as u32;
    if b+2*a>4{return Err(Error::InvalidDemoStock)}Ok(())
}
pub(crate) fn validate_ready(store:&PairStore,slot:u8)->R<()>{
    let p=demo_pack()?;let c=demo_catalog(&p)?;let bytes=store.load(slot,&p,&c)?;
    let session=Session::load(slot,&p,c,&bytes)?;validate_demo(&p,&session)
}
/// Static PlayWorld adapter. The existing controller performs actual movement,
/// reach ray, overlap/empty target gates. No alternate controller or raycast.
pub(crate) struct FiniteWorld{pack:Pack,session:Session}
impl FiniteWorld{
    pub(crate) fn new(pack:Pack,session:Session)->R<Self>{
        if pack.fingerprint()!=session.world().catalog().pack_fingerprint(){return Err(Error::Selection)}
        Ok(Self{pack,session})
    }
    pub(crate) fn selected_item(&self,name:&str)->R<PlacementToken>{
        Ok(self.session.bind_placement(&self.pack,item(&self.pack,name)?)?)
    }
    pub(crate) fn session(&self)->&Session{&self.session}
    pub(crate) fn total(&self,name:&str)->R<u16>{Ok(self.session.inventory().total(&self.pack,item(&self.pack,name)?)?)}
    fn craft(&mut self)->R<crafting::CraftResult>{Ok(self.session.craft_named(&self.pack,RECIPE)?)}
}
impl PlayWorld for FiniteWorld{
    type Material=PlacementToken;
    type Error=pair::Error;
    #[inline]fn occupied(&self,x:i32,y:i32,z:i32)->bool{self.session.world().solid(x,y,z)}
    fn remove_block(&mut self,x:i32,y:i32,z:i32)->Result<bool,Self::Error>{
        // Deliberately DESTROY, no inventory drop/refund, not survival mining.
        self.session.remove_no_drop(&self.pack,x,y,z)
    }
    fn place_block(&mut self,x:i32,y:i32,z:i32,b:PlacementToken)->Result<bool,Self::Error>{
        self.session.place_bound(&self.pack,b,x,y,z).map(|_|true)
    }
}
/// Local playable session owns the exact pair CAS bytes AND dedicated Store
/// with its retained directory lock; cannot accidentally save to another
/// store. Player position/camera/selection process-local, not persisted.
pub struct FiniteGame{game:Game<FiniteWorld>,store:PairStore,expected:Box<[u8]>,stale:bool,selection:u8}
impl FiniteGame{
    /// Explicit new independent native typed slot, finite starter slate4,
    /// no free amber or automatic crafting. Uses original terrain builder.
    pub fn create_demo(store:PairStore,slot:u8,seed:u32)->R<Self>{
        let pack=demo_pack()?;let catalog=demo_catalog(&pack)?;
        let slate=item(&pack,SLATE)?;
        let inventory=Inventory::from_slots(&pack,&[Some(Stack{item:slate,count:4}),None,None,None])?;
        let mut s=TypedSlots::new(catalog);s.create(slot,seed)?;
        let session=Session::new(&pack,s.into_playable()?,inventory)?;
        Self::create_from_session(store,pack,session)
    }
    /// Same path for the isolated host fixture. Private test/bench caller;
    /// not a UI to import arbitrary externally supplied world/player state.
    pub(crate) fn create_from_session(mut store:PairStore,pack:Pack,session:Session)->R<Self>{
        validate_demo(&pack,&session)?;
        let w=FiniteWorld::new(pack,session)?;let selected=w.selected_item(AMBER)?;
        let bytes=w.session.save()?;
        store.create(w.session.slot(),&bytes,&w.pack,w.session.world().catalog())?;
        Ok(Self{game:Game::from_play_world(w,selected),store,expected:bytes.into_boxed_slice(),stale:false,selection:2})
    }
    pub fn reopen_demo(store:PairStore,slot:u8)->R<Self>{
        let pack=demo_pack()?;let catalog=demo_catalog(&pack)?;
        let bytes=store.load(slot,&pack,&catalog)?;
        let session=Session::load(slot,&pack,catalog,&bytes)?;validate_demo(&pack,&session)?;
        let w=FiniteWorld::new(pack,session)?;let selected=w.selected_item(AMBER)?;
        Ok(Self{game:Game::from_play_world(w,selected),store,expected:bytes.into_boxed_slice(),stale:false,selection:2})
    }
    pub fn session(&self)->&Session{self.game.world.session()}
    pub fn position(&self)->[f32;3]{self.game.position}
    pub fn view_projection(&self,aspect:f32)->[f32;16]{self.game.view_projection(aspect)}
    pub fn total(&self,name:&str)->R<u16>{self.game.world.total(name)}
    pub fn select(&mut self,name:&str)->R<()>{
        if name!=AMBER&&name!=SLATE{return Err(Error::Selection)}
        let b=self.game.world.selected_item(name)?;
        self.game.set_validated_selection(b);self.selection=if name==SLATE{1}else{2};Ok(())
    }
    pub fn craft_amber(&mut self)->R<crafting::CraftResult>{
        if self.stale{return Err(Error::NeedsReopen)}
        self.game.world.craft()
    }
    /// Controller pulses: 1 deliberate destroy/no drop, 2 finite placement,
    /// 4 jump. No stock is an ordinary unsuccessful action, not a panic.
    pub fn step(&mut self,dt:f32,strafe:f32,forward:f32,look_x:f32,look_y:f32,action:u32)->R<Step>{
        if self.stale&&action&3!=0{return Err(Error::NeedsReopen)}
        match self.game.step_shared(dt,strafe,forward,look_x,look_y,action){
            Ok(true)=>Ok(Step::Changed),Ok(false)=>Ok(Step::Unchanged),
            Err(pair::Error::Inventory(crafting::Error::Insufficient))=>Ok(Step::NoStock),
            Err(e)=>Err(Error::Pair(e)),
        }
    }
    /// Explicit synchronous save only; no per-frame filesystem I/O.
    /// Production GL-owner queue pauses timing while this operation runs.
    /// On any persistence error preserve in-memory pair but block further
    /// durable-state actions until explicit inspection/reopen, no blind retry.
    pub fn save(&mut self)->R<bool>{
        if self.stale{return Err(Error::NeedsReopen)}
        let w=&self.game.world;let next=w.session.save()?;
        match self.store.update(w.session.slot(),&self.expected,&next,&w.pack,w.session.world().catalog()){
            Ok(changed)=>{if changed{self.expected=next.into_boxed_slice()}Ok(changed)}
            Err(e)=>{self.stale=true;Err(Error::Store(e))}
        }
    }
    pub fn needs_reopen(&self)->bool{self.stale}
    pub fn dirty(&self)->bool{self.stale||self.session().generation()!=u64::from_le_bytes(self.expected[8..16].try_into().unwrap())}
    pub fn selection(&self)->u8{self.selection}
    /// Explicit same-primary reload only. Dirty/uncertain session requires
    /// caller's confirmed discard; invalid/recovery-blocked primary keeps old
    /// in-memory pair and ticket. No new starter stock or fallback.
    pub fn reload(&mut self,confirmed_discard:bool)->R<()>{
        if self.dirty()&&!confirmed_discard{return Err(Error::Dirty)}
        let slot=self.session().slot();let p=demo_pack()?;let c=demo_catalog(&p)?;
        let bytes=self.store.load(slot,&p,&c)?;
        let session=Session::load(slot,&p,c,&bytes)?;validate_demo(&p,&session)?;
        let w=FiniteWorld::new(p,session)?;let selected=w.selected_item(AMBER)?;
        self.game=Game::from_play_world(w,selected);self.expected=bytes.into_boxed_slice();
        self.stale=false;self.selection=2;Ok(())
    }
    #[cfg(test)]pub(crate) fn pose(&mut self,p:[f32;3],yaw:f32,pitch:f32){self.game.position=p;self.game.yaw=yaw;self.game.pitch=pitch}
    #[cfg(test)]pub(crate) fn inject_save(&mut self,phase:&str){self.store.inject(phase,false)}
}
