// SPDX-License-Identifier: Apache-2.0
include!("modules.rs");
use owner::{Key,Format,Limits as OwnerLimits,HOT_BYTES,codec::MAX_BYTES};
use section_play::{Session,Frame};
use mesh::{Palette,Stats,MAX_SECTION_VERTICES};
use fixtures::{registry,inputs,refs};
fn shape(case:&str,seed:u32,x:i32,y:i32,z:i32)->usize{
    let r=(x as u32).wrapping_mul(0x9e37_79b1)^(z as u32).wrapping_mul(0x85eb_ca77)^(y as u32).wrapping_mul(0xc2b2_ae3d)^seed;
    let q=r^(r>>15);
    match case{
        "empty"=>0,
        "solid"=>1+(q%7)as usize,
        "unsupported"=>8,
        "checker"=>if (x+y+z)&1==0{1+(q%7)as usize}else{0},
        "sparse"=>if q%37==0{1+(q%7)as usize}else if q%79==0{8}else{0},
        "dense"=>if q%9==0{0}else if q%13==0{8}else{1+(q%7)as usize},
        // Synthetic aggregate-inspired classes: air-dominant, mixed,
        // other-only; not actual Minecraft coordinates or state distribution.
        "adversarial"=>{let i=x.rem_euclid(16)as usize+16*z.rem_euclid(16)as usize+256*y.rem_euclid(16)as usize;if (0..64).any(|j|(17+j*67)%4096==i)||(x+y+z)&1==0{3}else{0}},
        "clustered"=>if x.rem_euclid(16)<12{3}else{0},
        "aggregate"=>{
            let sx=x.div_euclid(16)as u32;let sz=z.div_euclid(16)as u32;
            let class=(sx.wrapping_mul(131)^sz.wrapping_mul(17)^seed)%216;
            if class<135{0}else if class<153{3}else if q%5==0{0}else{1+(q%7)as usize}
        }
        _=>unreachable!()
    }
}
fn main(){
    let reg=registry();let policy=Palette::new(&reg).unwrap();
    let cp=candidate::Palette::new(&reg).unwrap();let mut sections=0;let mut vertices=0usize;let mut max_vertices=0usize;let mut max_cap=0usize;let mut total=Stats::default();
    for seed in 5..=8u32{
        let center=Key{x:-65-(seed as i32),z:if seed%2==0{71}else{-72}};
        let f=Frame::new(center,1,-2).unwrap();let anchor=f.anchor();
        for case in ["empty","solid","unsupported","checker","sparse","dense","aggregate","adversarial","clustered"]{
            // A known-air body cavity inside center allows explicit validated
            // pose even when rest of synthetic section is entirely opaque or
            // unsupported. No arbitrary safe-spawn inference.
            let source=inputs(&reg,None,f,1,Format::Mcc1,|x,y,z|{
                if x==anchor[0]+8&&z==anchor[2]+8&&(1..=2).contains(&y){0}else{shape(case,seed,x,y,z)}
            });
            let s=Session::<true>::load(&reg,f,OwnerLimits{max_owned_payloads:19,max_owned_payload_bytes:18*HOT_BYTES+MAX_BYTES},Format::Mcc1,&refs(&source),[8.5,1.01,8.5]).unwrap();
            let mut out=Vec::new();let mut fast_out=Vec::new();
            for k in fixtures::incoming_keys(None,f,1){
                let old=s.entry(k).unwrap();
                let (reference,stats)=reference::section(&s,&reg,k);
                let(sig,fast)=mesh::build(&s,&policy,k,&mut out,MAX_SECTION_VERTICES).unwrap();
                reference::exact(&reference,&out);assert_eq!(stats,fast);let(_,cs)=candidate::build(&s,&cp,k,&mut fast_out,MAX_SECTION_VERTICES).unwrap();reference::exact(&out,&fast_out);assert_eq!((cs.known_faces,cs.deferred_faces,cs.unsupported_cells),(stats.known_faces,stats.deferred_faces,stats.unsupported_cells));assert_eq!(out.capacity(),fast_out.capacity());let(_,cs)=candidate::force_mask(&s,&cp,k,&mut fast_out,MAX_SECTION_VERTICES).unwrap();reference::exact(&out,&fast_out);assert_eq!((cs.known_faces,cs.deferred_faces,cs.unsupported_cells),(stats.known_faces,stats.deferred_faces,stats.unsupported_cells));
                assert_eq!(sig,mesh::signature(&s,&policy,k).unwrap());
                assert_eq!(old,s.entry(k).unwrap());
                sections+=1;vertices+=out.len();max_vertices=max_vertices.max(out.len());max_cap=max_cap.max(out.capacity());
                total.add(stats);
            }
            // Hard output cap cannot silently return partial geometry.
            if case=="checker"{
                let mut too_small=Vec::new();
                assert!(mesh::build(&s,&policy,center,&mut too_small,6).is_err());
                assert!(too_small.is_empty());assert!(candidate::build(&s,&cp,center,&mut too_small,6).is_err());assert!(too_small.is_empty());
            }
            // Even same logical names in a different registry (extra sorted
            // extension shifts raw IDs) must not reinterpret old payload.
            if seed==5&&case=="empty"{
                let mut lines=section_play::ORIGINAL.to_vec();lines.push(section_play::UNSUPPORTED);lines.push("aa:other");
                let foreign=owner::Registry::new(&lines).unwrap();let wrong=Palette::new(&foreign).unwrap();
                assert!(matches!(mesh::signature(&s,&wrong,center),Err(mesh::Error::Policy)));
                assert!(matches!(mesh::build(&s,&wrong,center,&mut out,MAX_SECTION_VERTICES),Err(mesh::Error::Policy)));let wrong=candidate::Palette::new(&foreign).unwrap();assert!(matches!(candidate::build(&s,&wrong,center,&mut out,MAX_SECTION_VERTICES),Err(candidate::Error::Policy)));
            }
        }
    }
    println!("PASS independent section geometry {sections} rebuilds, {vertices} exact ordered local vertices, known {} deferred {} unsupported {}, max vertices {max_vertices} cap {max_cap}; foreign policy and tiny cap fail",total.known_faces,total.deferred_faces,total.unsupported_cells);
}
