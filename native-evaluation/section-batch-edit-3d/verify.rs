// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod owner;mod door_pair;use owner::*;use owner::codec::{ColdSection,MAX_BYTES};
type Full=Vec<(Entry,Box<[u16;4096]>)>;
fn snap(o:&PayloadOwner<'_>)->(u64,Option<Ticket>,Full){(o.epoch(),o.pending_ticket(),o.frame().keys().map(|k|{let v=o.view(k).unwrap();(v.stamp,Box::new(*v.cells))}).collect())}
fn door_adapter(){
    use door_pair::*;
    let r=Registry::new(&LINES).unwrap();
    for style in [DoorStyle::NorthLeft,DoorStyle::EastRight]{
        let base=if style==DoorStyle::NorthLeft{0}else{4};
        for bottom in [-1i32,0,15,16]{
            let f=Frame::new(Shape::new(0,2).unwrap(),-1,-1,bottom.div_euclid(16)).unwrap();
            let x=-8;let z=-8;let coords=[[x,bottom,z],[x,bottom+1,z]];
            let files:Vec<_>=f.keys().map(|k|{
                let mut cells=[0u16;4096];
                for i in 0..2{let c=coords[i];if c[1].div_euclid(16)==k.y{let j=(c[0].rem_euclid(16)+16*c[2].rem_euclid(16)+256*c[1].rem_euclid(16))as usize;cells[j]=r.parse_line(LINES[base+i]).unwrap().raw();}}
                ColdSection::encode(&r,r.fingerprint(),[k.x*16,k.y*16,k.z*16],&cells).unwrap()
            }).collect();
            let refs:Vec<_>=files.iter().map(|c|c.bytes()).collect();let mut o=PayloadOwner::new(&r,f,OwnerLimits{max_payloads:5,max_payload_bytes:4*8192+MAX_BYTES},&refs).unwrap();
            let p=DoorPolicy::new(&o).unwrap();let pair=DoorPair::new(coords[0],style).unwrap();
            let (initial,off)=pair.read(&o,p).unwrap();assert!(!off);
            let rec=pair.set_power(&mut o,p,initial,false,true).unwrap();assert_eq!(rec.changed_cells,2);
            assert_eq!(rec.changed_sections,if bottom.rem_euclid(16)==15{2}else{1});
            let (on_stamps,on)=pair.read(&o,p).unwrap();assert!(on);
            let old=snap(&o);assert_eq!(pair.set_power(&mut o,p,initial,false,false),Err(DoorError::Stale));assert_eq!(snap(&o),old);
            let noop=pair.set_power(&mut o,p,on_stamps,true,true).unwrap();assert_eq!(noop.changed_cells,0);assert_eq!(snap(&o),old);
            let rec=pair.set_power(&mut o,p,on_stamps,true,false).unwrap();assert_eq!(rec.changed_cells,2);assert!(!pair.read(&o,p).unwrap().1);
        }
    }
    println!("PASS 8 original typed door pairs, both same-section and Y seam, exact no-op/stale proofs");
}
fn main(){door_adapter();
    let lines=["native_demo:door\thalf=lower\topen=false\tpowered=false","native_demo:door\thalf=upper\topen=false\tpowered=false","native_demo:door\thalf=lower\topen=true\tpowered=true","native_demo:door\thalf=upper\topen=true\tpowered=true","native_demo:marker"];
    let r=Registry::new(&lines).unwrap();let codes=lines.map(|s|r.parse_line(s).unwrap().raw());let marker=BoundCode{fingerprint:r.fingerprint(),raw:codes[4]};
    let mut checks=0u64;let mut exact=0u64;
    for (x,z,y) in [(0,0,0),(-2,1,-2),(1_874_999,-1_874_999,-64),(-1_874_999,1_874_999,62)]{
        let f=Frame::new(Shape::new(1,2).unwrap(),x,z,y).unwrap();let lower=Key{x,y,z};let upper=Key{y:y+1,..lower};
        let lo=15*256+8*16+8;let hi=8*16+8;
        let data:Vec<_>=f.keys().map(|k|{let mut a=[0;4096];if k==lower{a[lo]=codes[0]}if k==upper{a[hi]=codes[1]}ColdSection::encode(&r,r.fingerprint(),[k.x*16,k.y*16,k.z*16],&a).unwrap()}).collect();
        let refs:Vec<_>=data.iter().map(|c|c.bytes()).collect();let n=refs.len();
        let mut o=PayloadOwner::new(&r,f,OwnerLimits{max_payloads:2*n+1,max_payload_bytes:2*n*8192+MAX_BYTES},&refs).unwrap();
        let f2=Frame::new(Shape::new(1,2).unwrap(),x,z,if y<62{y+1}else{y-1}).unwrap();let t=o.begin(f2).unwrap();
        let incoming=o.incoming(t).unwrap()[0];let staged=ColdSection::encode(&r,r.fingerprint(),[incoming.x*16,incoming.y*16,incoming.z*16],&[0u16;4096]).unwrap();
        o.stage(t,incoming,staged.bytes()).unwrap();assert_eq!(o.memory().staged_payloads,1);assert_eq!(o.view_cells(incoming),None);
        let old=snap(&o);
        let mut changes=[CellChange{stamp:o.entry(lower).unwrap(),index:lo,expected:codes[0],new:BoundCode{fingerprint:r.fingerprint(),raw:codes[2]}},CellChange{stamp:o.entry(upper).unwrap(),index:hi,expected:codes[1],new:BoundCode{fingerprint:r.fingerprint(),raw:codes[3]}}];
        let mut bad=changes;bad[1].expected=0;assert_eq!(o.edit_batch(&bad),Err(BatchError::Owner(OwnerError::CurrentMismatch)));assert_eq!(snap(&o),old);checks+=1;
        bad=changes;bad[1].new.fingerprint=[0;32];assert_eq!(o.edit_batch(&bad),Err(BatchError::Owner(OwnerError::RegistryMismatch)));assert_eq!(snap(&o),old);checks+=1;
        bad=changes;bad[1].stamp.revision+=1;assert_eq!(o.edit_batch(&bad),Err(BatchError::Owner(OwnerError::Stale)));assert_eq!(snap(&o),old);checks+=1;
        assert_eq!(o.edit_batch(&[changes[1],changes[0]]),Err(BatchError::Order));assert_eq!(snap(&o),old);checks+=1;
        let noops=changes.map(|mut c|{c.new.raw=c.expected;c});let rec=o.edit_batch(&noops).unwrap();assert_eq!(rec.changed_cells,0);assert_eq!(snap(&o),old);assert_eq!(o.memory().staged_payloads,1);checks+=1;
        let rec=o.edit_batch(&changes).unwrap();assert_eq!((rec.epoch,rec.changed_sections,rec.changed_cells),(old.0+1,2,2));assert_eq!(o.pending_ticket(),None);assert_eq!(o.memory().staged_payloads,0);assert_eq!(o.commit(t),Err(OwnerError::Stale));
        assert_eq!(o.cell(lower,lo),Ok(Some(codes[2])));assert_eq!(o.cell(upper,hi),Ok(Some(codes[3])));
        for (prev,raw) in &old.2{let v=o.view(prev.key).unwrap();for i in 0..4096{let expected=if prev.key==lower&&i==lo{codes[2]}else if prev.key==upper&&i==hi{codes[3]}else{raw[i]};assert_eq!(v.cells[i],expected);exact+=1}
            if prev.key==lower||prev.key==upper{assert_eq!(v.stamp.revision,prev.revision+1);assert!(v.stamp.dirty)}else{assert_eq!(v.stamp,*prev)}
        }
        assert_eq!(o.edit_batch(&changes),Err(BatchError::Owner(OwnerError::Stale)));
        changes[0]=CellChange{stamp:o.entry(lower).unwrap(),index:lo,expected:codes[2],new:BoundCode{fingerprint:r.fingerprint(),raw:codes[0]}};changes[1]=CellChange{stamp:o.entry(upper).unwrap(),index:hi,expected:codes[3],new:BoundCode{fingerprint:r.fingerprint(),raw:codes[1]}};
        assert_eq!(o.edit_batch(&changes).unwrap().changed_cells,2);
        let before=snap(&o);let stamp=o.entry(lower).unwrap();let multi:Vec<_>=(0..64).map(|i|CellChange{stamp,index:i,expected:0,new:marker}).collect();
        let rec=o.edit_batch(&multi).unwrap();assert_eq!(rec.changed_cells,64);assert_eq!(rec.changed_sections,1);assert_eq!(o.entry(lower).unwrap().revision,stamp.revision+1);
        for (prev,raw) in &before.2{let v=o.view(prev.key).unwrap();for i in 0..4096{assert_eq!(v.cells[i],if prev.key==lower&&i<64{codes[4]}else{raw[i]});exact+=1}}
        let last=snap(&o);let too:Vec<_>=f.keys().map(|k|CellChange{stamp:o.entry(k).unwrap(),index:4095,expected:0,new:marker}).collect();assert_eq!(too.len(),18);
        assert_eq!(o.edit_batch(&too),Err(BatchError::SectionCount));assert_eq!(snap(&o),last);checks+=1;
    }
    println!("PASS actual MCC1 batch door seam/64-cell atomic changes: {checks} explicit refusal/no-op checks, {exact} exact full array comparisons; no persistence");
}
