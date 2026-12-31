// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Owner,Registry,Key,Format,Limits,HOT_BYTES,codec::MAX_BYTES};
use mesh::{Palette,Signature,Kind};
use certificate::Certificate;
use section_play::{ORIGINAL,UNSUPPORTED};
include!("../unified-slot-game/faces.rs");
const K:Key=Key{x:-2,z:3};
const LIM:Limits=Limits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES};
const F:[usize;4]=[0,1,4,5];
fn neighbor(k:Key,f:usize)->Option<Key>{match f{0=>Some(Key{x:k.x+1,z:k.z}),1=>Some(Key{x:k.x-1,z:k.z}),4=>Some(Key{x:k.x,z:k.z+1}),5=>Some(Key{x:k.x,z:k.z-1}),_=>None}}
fn sig(w:&Owner<'_,true>,p:&Palette,k:Key)->Signature{Signature{center:w.view(k).unwrap().stamp,neighbors:std::array::from_fn(|f|neighbor(k,f).and_then(|v|w.view(v).map(|v|v.stamp))),policy:p.fingerprint()}}
fn shape(x:i32,y:i32,z:i32)->usize{
 let q=(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77)^(y as u32).wrapping_mul(0xc2b2ae3d);
 if y==0{3}else if q%11==0{8}else if q%7==0{1+(q%7)as usize}else{0}
}
fn fill(w:&mut Owner<'_,true>,reg:&Registry,k:Key){
 let req=w.begin_move(k,Format::Mcc1).unwrap();let keys=w.incoming(req).unwrap().to_vec();
 for key in keys{let b=fixtures::bytes(reg,key,0,Format::Mcc1,shape);w.stage(req,key,&b).unwrap();}
 w.commit(req).unwrap();
}
fn class(ids:&[u16;8],raw:u16)->u8{if raw==ids[0]{0}else if ids[1..].contains(&raw){1}else{2}}
fn raw_neighbor(w:&Owner<'_,true>,k:Key,f:usize,lane:usize)->Option<u16>{
 let n=neighbor(k,f)?;let y=lane/16;let a=lane%16;
 let(x,z)=match f{0=>(0,a),1=>(15,a),4=>(a,0),5=>(a,15),_=>unreachable!()};
 Some(w.view(n)?.cells[x+16*z+256*y])
}
fn independent_border(w:&Owner<'_,true>,ids:&[u16;8],f:usize)->[u8;256]{
 std::array::from_fn(|l|raw_neighbor(w,K,f,l).map_or(3,|raw|class(ids,raw)))
}
fn exact_mesh(w:&Owner<'_,true>,ids:&[u16;8])->(Vec<[u32;6]>,[usize;3]){
 let center=w.view(K).unwrap();let mut out=Vec::new();let(mut known,mut deferred,mut unsupported)=(0,0,0);
 for y in 0..16{for z in 0..16{for x in 0..16{
  let raw=center.cells[x+16*z+256*y];
  let Some(id)=ids.iter().position(|&v|v==raw)else{unsupported+=1;continue};
  if id==0{continue}
  let rgb=if id==7{[230f32/255.,141f32/255.,47f32/255.]}else{PALETTE[id]};
  for face in &FACES{
   let nx=K.x*16+x as i32+face.normal[0];let ny=y as i32+face.normal[1];let nz=K.z*16+z as i32+face.normal[2];
   let n=if !(0..16).contains(&ny){None}else{w.view(Key{x:nx.div_euclid(16),z:nz.div_euclid(16)}).map(|v|v.cells[(nx.rem_euclid(16)+16*nz.rem_euclid(16)+256*ny)as usize])};
   match n.map(|raw|class(ids,raw)){Some(0)=>{},Some(1)=>continue,_=>{deferred+=1;continue}}
   let shade=rgb.map(|v|(v*face.brightness).to_bits());known+=1;
   for q in [0,1,2,0,2,3]{let c=face.corners[q];out.push([(x as f32+c[0]).to_bits(),(y as f32+c[1]).to_bits(),(z as f32+c[2]).to_bits(),shade[0],shade[1],shade[2]])}
  }
 }}}
 (out,[known,deferred,unsupported])
}
fn main(){
 let reg=fixtures::registry();let ids:[u16;8]=std::array::from_fn(|i|reg.parse_line(ORIGINAL[i]).unwrap().raw());let p=Palette::new(&reg).unwrap();
 let mut w=Owner::<true>::new(&reg,1,0,LIM).unwrap();fill(&mut w,&reg,K);
 let first=sig(&w,&p,K);let(mut cert,n)=Certificate::capture_owner(&w,&p,K).unwrap();assert_eq!(n,4);assert_eq!(cert.extra_bytes(),256);
 let mut accepted=0;let mut rejected=0;let mut cells=0;let mut ordered=0;
 // All 1,024 border lanes, transitions across all distinct classes, and
 // same class approved color/unsupported identity changes. Actual Owner edits.
 for f in F{
  let k=neighbor(K,f).unwrap();
  for lane in 0..256{
   let y=lane/16;let a=lane%16;let(x,z)=match f{0=>(0,a),1=>(15,a),4=>(a,0),5=>(a,15),_=>unreachable!()};
   let i=x+16*z+256*y;
   for line in [ORIGINAL[0],ORIGINAL[1],ORIGINAL[7],UNSUPPORTED,"minecraft:air",ORIGINAL[3]]{
    let before=independent_border(&w,&ids,f);let old=*cert.signature();
    let old_mesh=if lane%17==0{Some(exact_mesh(&w,&ids))}else{None};
    let old_stamp=w.view(k).unwrap().stamp;let next=w.edit_line(old_stamp,i,line).unwrap();
    let after=independent_border(&w,&ids,f);let now=sig(&w,&p,K);
    let chk=cert.refresh_owner(&w,&p).unwrap();
    assert_eq!(chk.reusable,before==after);assert_eq!(chk.scanned,usize::from(next!=old_stamp));
    if chk.reusable{
      accepted+=1;assert_eq!(cert.signature(),&now);
      if let Some(a)=old_mesh{let b=exact_mesh(&w,&ids);assert_eq!(a,b);ordered+=a.0.len();}
    }else{
      rejected+=1;assert_eq!(cert.signature(),&old);
      let(c,n)=Certificate::capture_owner(&w,&p,K).unwrap();assert_eq!(n,4);cert=c;
    }
    cells+=256;
   }
  }
  // Several interior changes cannot change certificate.
  for (j,i)in [1+16+256,2+2*16+3*256,7+9*16+15*256].into_iter().enumerate(){
   let before=exact_mesh(&w,&ids);let line=if j%2==0{ORIGINAL[7]}else{ORIGINAL[0]};
   let st=w.view(k).unwrap().stamp;w.edit_line(st,i,line).unwrap();
   let chk=cert.refresh_owner(&w,&p).unwrap();assert!(chk.reusable);
   let after=exact_mesh(&w,&ids);assert_eq!(before,after);ordered+=before.0.len();accepted+=1;
  }
 }
 // Center edit cannot reuse even if no geometry effect; owner identity
 // matters even with identical generated raw data/registry.
 let st=w.view(K).unwrap().stamp;w.edit_line(st,133,ORIGINAL[7]).unwrap();
 let now=sig(&w,&p,K);assert!(!cert.refresh_owner(&w,&p).unwrap().reusable);
 let p2=Palette::new(&reg).unwrap();let mut other=Owner::<true>::new(&reg,1,0,LIM).unwrap();fill(&mut other,&reg,K);
 let os=sig(&other,&p2,K);assert!(!cert.refresh_owner(&other,&p2).unwrap().reusable);
 // Missing/arrival is explicit invalidation. If no intermediate render
 // occurred, a retained center and re-entered exact same border may reuse.
 let mut fresh=Owner::<true>::new(&reg,1,0,LIM).unwrap();fill(&mut fresh,&reg,K);
 let old=sig(&fresh,&p,K);let(mut c,_)=Certificate::capture_owner(&fresh,&p,K).unwrap();
 fill(&mut fresh,&reg,Key{x:K.x+1,z:K.z});let shifted=sig(&fresh,&p,K);
 assert_eq!(shifted.center,old.center);assert!(shifted.neighbors[1].is_none());
 assert!(!c.refresh_owner(&fresh,&p).unwrap().reusable);assert_eq!(c.signature(),&old);
 let(mut missing,_)=Certificate::capture_owner(&fresh,&p,K).unwrap();
 fill(&mut fresh,&reg,K);let restored=sig(&fresh,&p,K);assert_eq!(restored.center,old.center);
 assert_ne!(restored.neighbors[1],old.neighbors[1]);
 assert!(!missing.refresh_owner(&fresh,&p).unwrap().reusable);
 assert!(c.refresh_owner(&fresh,&p).unwrap().reusable);
 // Multi-neighbor transaction: first changed border matches, second
 // mismatches. No partial stamp update; after restoring class, both refresh.
 let mut multi=Owner::<true>::new(&reg,1,0,LIM).unwrap();fill(&mut multi,&reg,K);
 let original=sig(&multi,&p,K);let(mut c,_)=Certificate::capture_owner(&multi,&p,K).unwrap();
 let plus=neighbor(K,0).unwrap();let minus=neighbor(K,1).unwrap();
 let st=multi.view(plus).unwrap().stamp;let pi=2+16+256;
 let old=multi.view(plus).unwrap().cells[pi];
 multi.edit_line(st,pi,if old==ids[0]{ORIGINAL[7]}else{ORIGINAL[0]}).unwrap();
 let mi=15+3*16+4*256;let st=multi.view(minus).unwrap().stamp;let old=multi.view(minus).unwrap().cells[mi];
 let old_line=reg.canonical(reg.from_raw(old).unwrap()).unwrap();
 multi.edit_line(st,mi,if old==ids[0]{ORIGINAL[7]}else{ORIGINAL[0]}).unwrap();
 let new=sig(&multi,&p,K);let check=c.refresh_owner(&multi,&p).unwrap();
 assert!(!check.reusable&&check.scanned==2&&check.changed==2);assert_eq!(c.signature(),&original);
 let st=multi.view(minus).unwrap().stamp;multi.edit_line(st,mi,old_line).unwrap();
 let new=sig(&multi,&p,K);let check=c.refresh_owner(&multi,&p).unwrap();
 assert!(check.reusable&&check.scanned==2&&check.changed==2);assert_eq!(c.signature(),&new);
 // Invalid policy or mismatched live view refuses capture. A signature
 // current from another owner cannot be substituted as a certificate.
 let mut foreign_lines=ORIGINAL.to_vec();foreign_lines.push(UNSUPPORTED);foreign_lines.push("aa:other");
 let foreign=Registry::new(&foreign_lines).unwrap();let fp=Palette::new(&foreign).unwrap();
 assert!(Certificate::capture_owner(&fresh,&fp,K).is_err());
 assert!(c.refresh_owner(&other,&p).is_ok_and(|v|!v.reusable));
 println!("PASS actual owner border edits: {accepted} reusable, {rejected} invalidated, {cells} independently compared boundary classes; {ordered} exact ordered vertices+stats on refreshed subsets; missing/arrival/reenter, owner/center/policy exact");
}
