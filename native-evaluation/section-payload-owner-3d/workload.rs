//! Original synthetic payloads/queries; no Minecraft or device measurements.
use super::owner::*;use std::collections::BTreeMap;
pub const CASES:[(u8,u8);3]=[(1,1),(1,8),(3,8)];
pub const QUERY_COUNT:usize=100_000;
pub type Map<'a>=BTreeMap<Key,&'a[u16;HOT_CELLS]>;
pub type Block=(i32,i32,i32);
#[derive(Clone,Copy)]pub struct ShapeCase{pub r:u8,pub h:u8}
impl ShapeCase{pub fn frame(self,x:i32,y:i32,z:i32)->Frame{Frame::new(Shape::new(self.r,self.h).unwrap(),x,z,y).unwrap()}pub fn start(self)->Frame{self.frame(-3,-6,2)}}
pub fn origin(k:Key)->[i32;3]{[k.x*16,k.y*16,k.z*16]}
pub fn raw(k:Key)->[u16;HOT_CELLS]{
    let hash=(k.x as u32).wrapping_mul(0x11_2B_95)^ (k.y as u32).wrapping_mul(0x43_79_11)^ (k.z as u32).wrapping_mul(0x12_59_67);
    if hash%8<5{return [if hash%2==0{0}else{3};HOT_CELLS]}
    let mut a=[0;HOT_CELLS];for (i,v) in a.iter_mut().enumerate(){*v=match (i as u32*11+hash)%23{0=>256,1=>3,2=>2,3=>1,_=>0}}a
}
pub fn reg()->Registry{Registry::new(&["native_demo:tile"]).unwrap()}
pub fn cold(r:&Registry,k:Key)->codec::ColdSection{codec::ColdSection::encode(r,r.fingerprint(),origin(k),&raw(k)).unwrap()}
pub fn limits(f:Frame)->OwnerLimits{let n=f.keys().count();OwnerLimits{max_payloads:2*n+1,max_payload_bytes:2*n*HOT_BYTES+codec::MAX_BYTES}}
pub fn encoded(r:&Registry,f:Frame)->Vec<codec::ColdSection>{f.keys().map(|k|cold(r,k)).collect()}
pub fn init<'a>(r:&'a Registry,f:Frame,input:&[codec::ColdSection])->PayloadOwner<'a>{let v:Vec<_>=input.iter().map(|x|x.bytes()).collect();PayloadOwner::new(r,f,limits(f),&v).unwrap()}
pub fn map<'a>(o:&'a PayloadOwner<'_>)->Map<'a>{o.frame().keys().map(|k|(k,o.view_cells(k).unwrap())).collect()}
pub fn key_index((x,y,z):Block)->(Key,usize){(Key{x:x.div_euclid(16),y:y.div_euclid(16),z:z.div_euclid(16)},(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize)}
pub fn rng(s:&mut u32)->u32{*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;*s}
pub fn fold(h:u64,v:Option<u16>)->u64{(h^u64::from(v.map_or(65536,u32::from))).wrapping_mul(0x100000001B3)}
pub const MODES:[&str;4]=["local","vertical_seam","random_hits","mixed_miss"];
pub fn queries(s:ShapeCase,mode:&str)->Vec<Block>{
    let mut seed=0x6EE7_589A;let f=s.start();let keys:Vec<_>=f.keys().collect();let mut q=Vec::with_capacity(QUERY_COUNT);
    let center=Key{x:-3,y:-6,z:2};let [cx,cy,cz]=origin(center);
    for i in 0..QUERY_COUNT{
        let local=|s:&mut u32|(rng(s)%16)as i32;
        let b=match mode{
            "local"=>(cx+local(&mut seed),cy+local(&mut seed),cz+local(&mut seed)),
            "vertical_seam"=>{let edge=(i%usize::from(s.h))as i32;let y=cy+16*(edge+1)+if i%2==0{-1}else{0};(cx+local(&mut seed),y,cz+local(&mut seed))},
            "random_hits"|"mixed_miss"=>{
                let k=keys[(rng(&mut seed)as usize)%keys.len()];let [x,y,z]=origin(k);let b=(x+local(&mut seed),y+local(&mut seed),z+local(&mut seed));
                if mode=="mixed_miss"&&i%3==0{match i%9{0=>(b.0,b.1+16*i32::from(s.h),b.2),3=>(b.0+16*(2*i32::from(s.r)+1),b.1,b.2),_=>(b.0,b.1,b.2-16*(2*i32::from(s.r)+1))}}else{b}
            },_=>unreachable!()
        };q.push(b);
    }q
}
pub fn oracle(f:Frame,qs:&[Block])->(u64,usize){let cells:BTreeMap<_,_>=f.keys().map(|k|(k,Box::new(raw(k)))).collect();let mut digest=0xcbf29ce484222325;let mut hits=0;for &b in qs{let(k,i)=key_index(b);let x=cells.get(&k).map(|a|a[i]);hits+=usize::from(x.is_some());digest=fold(digest,x)}(digest,hits)}
pub struct Stage{pub target:Frame,pub keys:Vec<Key>,pub bytes:Vec<codec::ColdSection>}
pub const MOVES:[&str;4]=["vertical","horizontal","diagonal","teleport"];
pub fn stages(r:&Registry,s:ShapeCase,mode:&str)->Vec<Stage>{
    let mut prev=s.start();let(x,y,z)=(-3,-6,2);let mut out=vec![];
    for j in 0..8{let d=(j%2==0)as i32;let target=match mode{
        "vertical"=>s.frame(x,y+d,z),"horizontal"=>s.frame(x+d,y,z),"diagonal"=>s.frame(x+d,y+d,z-d),"teleport"=>s.frame(x+17*d,y+13*d,z-19*d),_=>unreachable!()
    };let keys:Vec<_>=target.keys().filter(|&k|!prev.contains(k)).collect();assert!(!keys.is_empty());let bytes=keys.iter().map(|&k|cold(r,k)).collect();out.push(Stage{target,keys,bytes});prev=target;}out
}
