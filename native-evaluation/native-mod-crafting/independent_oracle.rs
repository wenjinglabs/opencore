#![allow(dead_code)]
#[path="../native-mod-manifest/manifest.rs"]mod manifest;
#[path="crafting.rs"]mod crafting;
use crafting::{Inventory,Stack,Error,CraftPath,CraftResult};
use manifest::{Pack,BoundItem};
type Slot=Option<(usize,u8)>;
const L:[u8;12]=[1,2,3,4,8,16,24,32,64,64,64,64];
fn rng(x:&mut u64)->u64{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x}
fn put(v:&mut [Slot],id:usize,mut n:u16)->Result<(),Error>{
 if !(1..=4096).contains(&n){return Err(Error::Count)}
 let cap:u16=v.iter().map(|s|match s{None=>u16::from(L[id]),Some((i,q))if *i==id=>u16::from(L[id]-q),_=>0}).sum();
 if cap<n{return Err(Error::NoRoom)}
 for s in v.iter_mut(){if let Some((i,q))=s{if *i==id{let k=n.min(u16::from(L[id]-*q));*q+=k as u8;n-=k}}}
 for s in v.iter_mut(){if n>0&&s.is_none(){let k=n.min(u16::from(L[id]));*s=Some((id,k as u8));n-=k}}
 assert_eq!(n,0);Ok(())
}
fn pull(v:&mut [Slot],id:usize,mut n:u16)->Result<(),Error>{
 if !(1..=4096).contains(&n){return Err(Error::Count)}
 let count:u16=v.iter().filter_map(|s|s.filter(|s|s.0==id)).map(|s|u16::from(s.1)).sum();
 if count<n{return Err(Error::Insufficient)}
 for s in v.iter_mut(){if let Some((i,c))=s{if *i==id{let k=n.min(u16::from(*c));*c-=k as u8;n-=k;if *c==0{*s=None}}}}
 assert_eq!(n,0);Ok(())
}
fn recipe(v:&mut[Slot],kind:usize,ids:&[BoundItem;12])->Result<CraftResult,Error>{
 let (inputs,out,q)=match kind{0=>(vec![(0,1),(1,2),(2,3),(3,4),(4,8),(5,9),(6,10),(7,11),(8,12)],9,5),
  1=>(vec![(9,1),(10,3)],11,2),_=>(vec![(0,1)],10,4)};
 let mut tmp=v.to_vec();for (i,n) in &inputs{pull(&mut tmp,*i,*n)?;}put(&mut tmp,out,q)?;v.copy_from_slice(&tmp);
 Ok(CraftResult{output:ids[out],count:q as u8,consumed:inputs.iter().map(|x|x.1).sum()})
}
fn make_pack(rev:bool)->Pack{
 let mut text="NMOD1\treview\t1.0.0\n".to_owned();for i in if rev{(0..12).rev().collect::<Vec<_>>()}else{(0..12).collect::<Vec<_>>()}{
  text.push_str(&format!("item\treview:i{i:02}\t{}\tplain\n",L[i]));
 }
 let mut r="recipe\treview:r0\tshapeless\treview:i09\t5".to_owned();for(i,n)in[1,2,3,4,8,9,10,11,12].iter().enumerate(){r.push_str(&format!("\treview:i{i:02}={n}"));}r.push('\n');
 text.push_str(&r);text.push_str("recipe\treview:r1\tshapeless\treview:i11\t2\treview:i09=1\treview:i10=3\nrecipe\treview:r2\tshapeless\treview:i10\t4\treview:i00=1\n");
 manifest::assemble(&[&text]).unwrap()
}
fn crc(bytes:&[u8])->u32{let mut c=0xffffffffu32;for b in bytes{for i in 0..8{let bit=(c^(u32::from(*b)>>i))&1;c>>=1;if bit==1{c^=0xedb88320}}}c^0xffffffff}
fn snap(v:&[Slot],p:&Pack,ids:&[BoundItem;12])->Vec<u8>{let mut b=b"NMIN\x01\x00".to_vec();b.push(v.len()as u8);b.push(0);b.extend_from_slice(&p.fingerprint());for s in v{let (raw,c)=match s{Some((i,c))=>(ids[*i].id().raw(),*c),None=>(0,0)};b.extend_from_slice(&raw.to_le_bytes());b.extend_from_slice(&[c,0]);}let z=crc(&b);b.extend_from_slice(&z.to_le_bytes());b}
fn check(v:&[Slot],a:&Inventory,p:&Pack,ids:&[BoundItem;12],rev:u64){
 assert_eq!(a.revision(),rev);assert_eq!(a.len(),v.len());assert_eq!(a.save(),snap(v,p,ids));assert_eq!(a.fingerprint(),p.fingerprint());for(i,s)in v.iter().enumerate(){assert_eq!(a.get_slot(p,i).unwrap(),s.map(|(i,count)|Stack{item:ids[i],count}));}
}
fn main(){
 assert_eq!(crc(b"123456789"),0xcbf43926);
 let p=make_pack(false);let q=make_pack(true);assert_eq!(p.fingerprint(),q.fingerprint());
 let ids=std::array::from_fn(|i|p.item_by_name(&format!("review:i{i:02}")).unwrap());
 for i in 0..12{assert_eq!(ids[i],q.item_by_name(&format!("review:i{i:02}")).unwrap());}
 let mut r=0x21378a8bcff49d_u64;let mut calls=0;let mut rejects=0;let mut commits=0;let mut craft_ok=0;
 for round in 0..48{
  let n=if round%3==0{64}else{(rng(&mut r)%65)as usize};let m=if round%4==0{64}else{(rng(&mut r)%65)as usize};
  let mut a=Inventory::new(&p,n).unwrap();let mut b=Inventory::new(&q,m).unwrap();let(mut va,mut vb)=(vec![None;n],vec![None;m]);let(mut ra,mut rb)=(1u64,1u64);
  for t in 0..2500 {
   let id=(rng(&mut r)%12)as usize;let n=if t%191==0{u16::MAX}else{(rng(&mut r)%84)as u16};let (x,y)=if t%2==0{(&mut a,&mut b)}else{(&mut b,&mut a)};let(v,w)=if t%2==0{(&mut va,&mut vb)}else{(&mut vb,&mut va)};let (rx,ry)=if t%2==0{(&mut ra,&mut rb)}else{(&mut rb,&mut ra)};
   let mut before=v.clone();let mut after=w.clone();let act=rng(&mut r)%9;calls+=1;
   let result=match act{
    0|1=>{let e=put(&mut before,id,n);assert_eq!(x.insert(&p,ids[id],n),e);e},
    2=>{let e=pull(&mut before,id,n);assert_eq!(x.remove(&p,ids[id],n),e);e},
    3=>{let e=pull(&mut before,id,n).and_then(|_|put(&mut after,id,n));assert_eq!(x.transfer_to(y,&p,ids[id],n),e.map(|_|n));e},
    4|5|6=>{let kind=(rng(&mut r)%3)as usize;let e=recipe(&mut before,kind,&ids);let name=format!("review:r{kind}");let z=x.craft_named_path(&p,&name,if act==4{CraftPath::Indexed}else{CraftPath::Scan});assert_eq!(z,e);if e.is_ok(){craft_ok+=1}e.map(|_|())},
    7=>{let saved=snap(v,&p,&ids);assert_eq!(x.restore(&p,&saved),Ok(false));Ok(())},
    _=>{for s in &mut before{let i=(rng(&mut r)%12)as usize;*s=if rng(&mut r)%3==0{None}else{Some((i,1+(rng(&mut r)%u64::from(L[i]))as u8))};}let data=snap(&before,&q,&ids);assert_eq!(x.restore(&q,&data),Ok(*v!=before));Ok(())}
   };
   if result.is_ok(){if *v!=before{*v=before;*rx+=1;commits+=1}if *w!=after{*w=after;*ry+=1;commits+=1}}
   else{rejects+=1}
   check(v,x,&p,&ids,*rx);check(w,y,&p,&ids,*ry);
  }
 }
 // Exhaustive raw u16 persisted identity domain with valid CRC. Unknown
 // raw, zero raw + nonzero count, and bound mismatch cannot enter storage.
 let mut a=Inventory::new(&p,1).unwrap();let fresh=a.clone();let mut good=0;let mut bad=0;
 for raw in 0..=u16::MAX{
  let mut s=snap(&[None],&p,&ids);s[40..42].copy_from_slice(&raw.to_le_bytes());s[42]=1;let z=crc(&s[..44]);s[44..].copy_from_slice(&z.to_le_bytes());
  let accepted=ids.iter().any(|i|i.id().raw()==raw);
  let result=a.restore(&p,&s);assert_eq!(result.is_ok(),accepted);if accepted{good+=1;a=fresh.clone()}else{bad+=1;assert_eq!(a,fresh)}
 }
 let other=manifest::assemble(&["NMOD1\tother\t1.0.0\nitem\tother:one\t64\tplain\n"]).unwrap();let foreign=other.item_by_name("other:one").unwrap();
 assert_eq!(a.insert(&p,foreign,1),Err(Error::PackMismatch));assert_eq!(a.restore(&other,&fresh.save()),Err(Error::PackMismatch));assert_eq!(a,fresh);
 let mut b=Inventory::new(&other,1).unwrap();assert_eq!(a.transfer_to(&mut b,&p,ids[0],1),Err(Error::PackMismatch));assert_eq!(a,fresh);
 let mut one=Inventory::from_slots(&p,&[Some(Stack{item:ids[0],count:1})]).unwrap();let initial=one.clone();assert_eq!(one.craft_exact(&p,&[(ids[0],1),(ids[0],1)]).is_err(),true);assert_eq!(one,initial);
 let good=usize::try_from(good).unwrap();
 println!("PASS {calls} independent atomic inventory/craft/restore ops, {rejects} no-change rejects, {commits} revision commits, {craft_ok} crafts exact; all 65536 raw NMIN codes ({good} accepted, {bad} rejected), independent CRC+byte layout and cross-pack scope");
}
