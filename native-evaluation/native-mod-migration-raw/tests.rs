use super::*;
const OLD:&str="NMOD1\tm\t1.0.0\nblock\tm:b\tstorage_only\nstate\tm:b\tv=a\nstate\tm:b\tv=b\nblock\tm:gone\tstorage_only\nstate\tm:gone";
const NEW:&str="NMOD1\tm\t2.0.0\nblock\tm:a\tstorage_only\nstate\tm:a\nblock\tm:b\tstorage_only\nstate\tm:b\tv=a\nstate\tm:b\tv=b";
fn setup()->(Pack,Pack){(assemble(&[OLD]).unwrap(),assemble(&[NEW]).unwrap())}
fn fix_crc(b:&mut[u8]){let n=b.len()-4;let c=registry::crc32(&b[..n]);b[n..].copy_from_slice(&c.to_le_bytes());}
fn source_wire(reg:&Registry,origin:[i32;3],raws:&[u16])->Vec<u8>{
 assert_eq!(raws.len(),4096);let mut v=Vec::new();v.extend_from_slice(b"MCS2");v.extend_from_slice(&[1,2,2,0]);v.extend_from_slice(&reg.fingerprint());
 for x in origin{v.extend_from_slice(&x.to_le_bytes())}for &r in raws{v.extend_from_slice(&r.to_le_bytes())}
 v.extend_from_slice(&0u32.to_le_bytes());fix_crc(&mut v);v
}
fn same(a:&SectionMigration,b:&SectionMigration){assert_eq!(a.identity,b.identity);assert_eq!(a.origin,b.origin);assert_eq!(a.cells,b.cells);assert_eq!(a.rewritten,b.rewritten);assert_eq!(a.source_sha256,b.source_sha256);assert_eq!(a.target_sha256,b.target_sha256);assert_eq!(a.bytes(),b.bytes());}
fn exact(plan:&MigrationPlan<'_>,scope:[u8;32],wire:&[u8])->Result<SectionMigration,Error>{
 let snap=wire.to_owned();let a=plan.migrate_section(scope,wire);let b=plan.migrate_section_raw(scope,wire);assert_eq!(snap,wire);
 match(&a,&b){(Ok(a),Ok(b))=>same(a,b),(Err(a),Err(b))=>assert_eq!(a,b),_=>panic!("different outcome")}
 b
}
fn max_pack(new:bool)->Pack{
 let mut docs=vec![];for j in 0..8{let o=format!("p{j:02}");let mut s=format!("NMOD1\t{o}\t{}.0.0\nblock\t{o}:b\tstorage_only\n",if new{2}else{1});
  for i in usize::from(new)..usize::from(new)+512{s.push_str(&format!("state\t{o}:b\tv=s{i:03}\n"))}docs.push(s)}
 let refs:Vec<_>=docs.iter().map(String::as_str).collect();assemble(&refs).unwrap()
}
#[test]fn actual_entire_max_registry_and_stable_raw_domain(){
 let(a,b)=(max_pack(false),max_pack(true));assert_eq!(a.registry().len(),4211);assert_eq!(b.registry().len(),4211);
 let mut valid=vec![];let mut invalid=0;for raw in 0..=u16::MAX{let x=a.registry().from_raw(raw);let y=b.registry().from_raw(raw);let expect=raw<115||(256..4352).contains(&raw);assert_eq!(x.is_some(),expect);assert_eq!(y.is_some(),expect);if expect{valid.push(raw)}else{invalid+=1}}assert_eq!(valid.len(),4211);assert_eq!(invalid,61325);
 let mut checked=0;
 for p in[MigrationPlan::new(&a,&a,Index::Direct).unwrap(),MigrationPlan::new(&a,&a,Index::Sorted).unwrap()]{
   for part in valid.chunks(4096){let mut raws=[0;4096];raws[..part.len()].copy_from_slice(part);
      let w=source_wire(a.registry(),[30_000_000,-30_000_000,0],&raws);let target=exact(&p,a.fingerprint(),&w).unwrap();assert_eq!(target.bytes(),w);assert_eq!(target.rewritten,0);checked+=part.len();
   }
 }
 assert_eq!(checked,8422);
 let p=MigrationPlan::new(&a,&b,Index::Direct).unwrap();
 let mut common=Vec::new();let mut absent=Vec::new();
 for r in valid{match p.lookup_state_raw(a.fingerprint(),a.registry().fingerprint(),r).unwrap(){Mapping::Mapped(t)=>common.push((r,t)),Mapping::Unmapped(Unmapped::Missing)=>absent.push(r),_=>panic!()}}
 assert_eq!(common.len(),4203);assert_eq!(absent.len(),8);
 for part in common.chunks(4096){let mut raws=[0;4096];let mut targets=[0;4096];for(i,&(r,t))in part.iter().enumerate(){raws[i]=r;targets[i]=t}let w=source_wire(a.registry(),[-30_000_000,30_000_000,-16],&raws);let out=exact(&p,a.fingerprint(),&w).unwrap();assert_eq!(out.bytes(),source_wire(b.registry(),[-30_000_000,30_000_000,-16],&targets));}
 for raw in absent{let mut x=[0;4096];x[4095]=raw;let w=source_wire(a.registry(),[0;3],&x);assert_eq!(exact(&p,a.fingerprint(),&w).err(),Some(Error::Unmapped{kind:Kind::State,position:4095,raw,reason:Unmapped::Missing}));}
}
#[test]fn actual_hostile_wires_and_error_order_exact(){
 let(a,b)=setup();let p=MigrationPlan::new(&a,&b,Index::Direct).unwrap();
 let w=source_wire(a.registry(),[0;3],&[0;4096]);
 for n in 0..w.len(){assert_eq!(exact(&p,a.fingerprint(),&w[..n]).err(),Some(Error::Registry(registry::Error::Length)))}
 let mut big=w.clone();big.resize(2_000_000,0);assert_eq!(exact(&p,a.fingerprint(),&big).err(),Some(Error::Registry(registry::Error::Length)));
 let mut x=w.clone();x[0]=0;fix_crc(&mut x);assert_eq!(exact(&p,a.fingerprint(),&x).err(),Some(Error::Registry(registry::Error::Header)));
 for i in 4..8{let mut x=w.clone();x[i]^=0x80;fix_crc(&mut x);assert_eq!(exact(&p,a.fingerprint(),&x).err(),Some(Error::Registry(registry::Error::Header)))}
 let mut x=w.clone();x[8]^=1;fix_crc(&mut x);assert_eq!(exact(&p,a.fingerprint(),&x).err(),Some(Error::Registry(registry::Error::RegistryMismatch)));
 let mut x=w.clone();x[100]^=1;assert_eq!(exact(&p,a.fingerprint(),&x).err(),Some(Error::Registry(registry::Error::Checksum)));
 for raw in [115u16,116,200,255,259,511,4351,4352,65534,65535]{for pos in [0,2047,4095]{let mut x=w.clone();x[52+2*pos..54+2*pos].copy_from_slice(&raw.to_le_bytes());fix_crc(&mut x);assert_eq!(exact(&p,a.fingerprint(),&x).err(),Some(Error::Registry(registry::Error::UnknownCode)))}}
 for axis in 0..3{for v in [i32::MIN,i32::MAX,-30_000_016,30_000_016,1,-1]{let mut o=[0;3];o[axis]=v;assert_eq!(exact(&p,a.fingerprint(),&source_wire(a.registry(),o,&[0;4096])).err(),Some(Error::Registry(registry::Error::Origin)))}}
 assert_eq!(exact(&p,b.fingerprint(),&w).err(),Some(Error::Identity));
 assert_eq!(exact(&p,b.fingerprint(),&[]).err(),Some(Error::Identity));
 let foreign=source_wire(b.registry(),[0;3],&[0;4096]);assert_eq!(exact(&p,a.fingerprint(),&foreign).err(),Some(Error::Registry(registry::Error::RegistryMismatch)));
}
#[test]fn randomized_full_derived_state_identity(){
 let(a,b)=setup();let canon=["minecraft:air","minecraft:stone","m:b\tv=a","m:b\tv=b"];let mut h=0x734a12feu64;let mut rewritten=0;
 for index in [Index::Sorted,Index::Direct]{let p=MigrationPlan::new(&a,&b,index).unwrap();for j in 0..64{
   let mut lines=vec![];for _ in 0..4096{h=h.wrapping_mul(6364136223846793005).wrapping_add(1);lines.push(canon[(h>>32)as usize%4])}
   let o=[-16*j,16*j,16];let input=Section::from_lines(o,a.registry(),&lines).unwrap().save(a.registry()).unwrap();let expected=Section::from_lines(o,b.registry(),&lines).unwrap().save(b.registry()).unwrap();
   let out=exact(&p,a.fingerprint(),&input).unwrap();assert_eq!(out.bytes(),expected);rewritten+=out.rewritten;assert_eq!(Section::load(out.bytes(),b.registry()).unwrap().origin(),o);
 }}
 assert!(rewritten>0);
}
#[test]fn all_valid_gaps_boundary_source_lookup(){
 // Exhaustive u16 domain across both plan index representations and both
 // versions. Actual hostile wire checks above exercise decoding, not only
 // lookup. All valid source ids also exercised in actual full-size wires.
 let(a,b)=setup();for idx in[Index::Sorted,Index::Direct]{let p=MigrationPlan::new(&a,&b,idx).unwrap();for raw in 0..=u16::MAX{
   let x=p.lookup_state_raw(a.fingerprint(),a.registry().fingerprint(),raw);
   if let Some(s)=a.registry().from_raw(raw){let name=a.registry().canonical(s).unwrap();match b.registry().parse_line(name){Ok(t)=>assert_eq!(x,Ok(Mapping::Mapped(t.raw()))),Err(_)=>assert_eq!(x,Ok(Mapping::Unmapped(Unmapped::Missing)))}}else{assert_eq!(x,Err(Error::UnknownSource{kind:Kind::State,raw}))}
 }}
}
