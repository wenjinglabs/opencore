// These inputs exercise adaptive scratch's direct-window, probe-limit, temporary
// dense and full u32 fallback. Entry order depends on repetitions, never hash order.
use base::paletted::{PalettedContainer as B,Strategy as BS};
use trial::paletted::{PalettedContainer as T,Strategy as TS};
fn main(){
 let mut ntests=0;
 for k in [17usize,31,64,127,128,129,255,256,257,511,512,513,1023,1024,1025,2048,4096]{
  for shape in 0..8{for phase in 0..3{
   let v:Vec<_>=(0..4096usize).map(|i|{
    let seq=match phase{0=>i%k,1=>(i*271+17)%k,_=>if i<4096-k{0}else{i-(4096-k)}};
    let s=seq as u32;
    match shape{0=>(s%64)*1024,1=>(s*40503+0xabcd)&65535,2=>u32::MAX-s*1024,3=>(s*257)&65535,
    4=>65024+s,5=>if i==4095{u32::MAX}else{(s*127)&65535},
    6=>if s<512{s}else{((s-512)*1024)+70000},
    _=>if i==4000{0}else{70000+((s*199)&65535)}}
   }).collect();
   let b=B::from_values(BS::blocks(32),&v);let t=T::from_values(TS::blocks(32),&v);
   assert_eq!(b.bits(),t.bits());assert_eq!(b.palette_values(),t.palette_values());assert_eq!(b.to_wire(),t.to_wire());
   let bp=b.pack();let tp=t.pack();assert_eq!(bp.palette,tp.palette);assert_eq!(bp.bits,tp.bits);assert_eq!(bp.data,tp.data);
   let mut vv=vec![0;4096];t.unpack(&mut vv);assert_eq!(vv,v);ntests+=1;
  }}
 }
 println!("matched {ntests} additional cutoff/collision/hash-fallback scenarios, wire+packed+flat");
}
