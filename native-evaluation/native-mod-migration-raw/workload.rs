//! Synthetic exact original Pack/section workload; no actual world or mods.
use native_migration::*;
pub use crate::base_workload::{CASES,pack,state_ids,oracle_state,rng,fold,hash_info};
pub const MODES:[&str;5]=["uniform_air","builtin_mix","local_palette","wide_mix","late_unmapped"];
pub const VOLUMES:usize=8;
pub struct Sample{pub input:Vec<u8>,pub expected:Option<Vec<u8>>,pub error:Option<Error>,pub rewritten:usize,pub distinct:usize}
pub fn samples(old:&Pack,new:&Pack,mode:&str)->Vec<Sample>{
    let a=state_ids(old);let b=state_ids(new);
    let mapped:Vec<_>=a.iter().filter_map(|(r,s)|match oracle_state(&a,&b,*r).unwrap(){Mapping::Mapped(t)=>Some((*r,t,*s)),_=>None}).collect();
    let missing=a.iter().find(|(r,_)|matches!(oracle_state(&a,&b,*r).unwrap(),Mapping::Unmapped(Unmapped::Missing))).copied().unwrap();
    let mut rng_state=0x9438c1d2u64;let mut out=Vec::new();
    for j in 0..VOLUMES{
        let o=match j%4{0=>[-30_000_000,16,30_000_000],1=>[-16,-16,0],2=>[16,48,-32],_=>[30_000_000,-30_000_000,-30_000_000]};
        let mut src=Vec::with_capacity(4096);let mut dst=Vec::with_capacity(4096);let mut seen=std::collections::BTreeSet::new();let mut rewritten=0;
        // Independent actual canonical-name equality via linear oracle. No
        // candidate-generated expected labels/codes or source wire.
        let ext:Vec<_>=mapped.iter().filter(|m|m.0>=256).copied().collect();
        let local:Vec<_>=(0..8).map(|i|ext[(j*13+i*7)%ext.len()]).collect();
        for i in 0..4096{
            let v=rng(&mut rng_state) as usize;
            let (r,t,s)=match mode{
                "uniform_air"=>mapped[0],
                "builtin_mix"=>mapped[v%115],
                "local_palette"=>if (i/64+j)%8<3{mapped[0]}else{local[(i/4+v%3)%8]},
                "wide_mix"|"late_unmapped"=>mapped[v%mapped.len()],
                _=>panic!()
            };
            src.push(s);dst.push(new.registry().canonical(new.registry().from_raw(t).unwrap()).unwrap());seen.insert(r);rewritten+=usize::from(t!=r);
        }
        let mut error=None;
        if mode=="late_unmapped"{
            src[4095]=missing.1;seen.clear();for s in &src{seen.insert(old.registry().parse_line(s).unwrap().raw());}
            error=Some(Error::Unmapped{kind:Kind::State,position:4095,raw:missing.0,reason:Unmapped::Missing});
        }
        let input=Section::from_lines(o,old.registry(),&src).unwrap().save(old.registry()).unwrap();
        let expected=error.is_none().then(||Section::from_lines(o,new.registry(),&dst).unwrap().save(new.registry()).unwrap());
        out.push(Sample{input,expected,error,rewritten:if error.is_none(){rewritten}else{0},distinct:seen.len()});
    }out
}
pub fn run(plan:&MigrationPlan<'_>,scope:[u8;32],path:usize,x:&Sample)->Result<SectionMigration,Error>{
    if path==0{plan.migrate_section(scope,&x.input)}else{plan.migrate_section_raw(scope,&x.input)}
}
pub fn check(plan:&MigrationPlan<'_>,x:&Sample,result:Result<SectionMigration,Error>,h:u64)->(u64,usize,usize,usize){
    match (result,x.expected.as_ref(),x.error){
        (Ok(z),Some(expected),None)=>{assert_eq!(z.identity,plan.identity());assert_eq!(z.bytes(),expected);assert_eq!(z.rewritten,x.rewritten);assert_eq!(z.cells,4096);let h=z.bytes().iter().fold(h,|a,&b|fold(a,u64::from(b)));(h,1,z.rewritten,z.bytes().len())}
        (Err(e),None,Some(ex))=>{assert_eq!(e,ex);let Error::Unmapped{raw,position,..}=e else{unreachable!()};(fold(fold(fold(h,0xffff),raw as u64),position as u64),0,0,0)}
        _=>panic!("different result")
    }
}
