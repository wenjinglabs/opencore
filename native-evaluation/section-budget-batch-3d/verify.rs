// SPDX-License-Identifier: Apache-2.0
#![allow(dead_code)]
mod owner;use owner::*;
fn main(){
    let r=Registry::new(&["native_demo:tile"]).unwrap();let raw=r.parse_line("native_demo:tile").unwrap().raw();
    let value=BoundCode{fingerprint:r.fingerprint(),raw};let air=BoundCode{fingerprint:r.fingerprint(),raw:0};
    let mut checks=0usize;let mut exact=0usize;
    for (radius,height) in [(0,2),(1,2),(3,8)]{
        let f=Frame::new(Shape::new(radius,height).unwrap(),-3,-3,-2).unwrap();
        let n=f.keys().count();let cap=BudgetLimits{bytes:2*n*HOT_BYTES+3*WIRE_BYTES,slots:2*n+3,jobs:2};
        let mut o=BudgetedOwner::new_original(&r,f,cap,|_,a|a.fill(0)).unwrap();
        let observer=o.observer();let old=f.keys().next().unwrap();let next=Key{y:old.y+1,..old};assert!(f.contains(next));
        let target=Frame::new(Shape::new(radius,height).unwrap(),123,-321,-12).unwrap();
        let t=o.begin(target).unwrap();let keys=o.incoming(t).unwrap().to_vec();assert!(keys.len()>=2);
        let mut j1=o.reserve_job(t,keys[0]).unwrap();j1.encode(&r,&[0u16;4096]).unwrap();
        let mut j2=o.reserve_job(t,keys[1]).unwrap();j2.encode(&r,&[0u16;4096]).unwrap();
        o.stage(&j1).unwrap();assert_eq!(o.owner_memory().staged_payloads,1);
        let before=o.budget();assert_eq!(before.current_bytes,2*n*HOT_BYTES+2*WIRE_BYTES);
        let edits=[CellChange{stamp:o.entry(old).unwrap(),index:4095,expected:0,new:value},CellChange{stamp:o.entry(next).unwrap(),index:0,expected:0,new:value}];
        let mut bad=edits;bad[1].expected=raw;
        assert!(o.edit_batch(&bad).is_err());assert_eq!(o.budget(),before);assert_eq!(o.pending_ticket(),Some(t));assert_eq!(o.owner_memory().staged_payloads,1);
        let noop=edits.map(|mut a|{a.new=air;a});assert_eq!(o.edit_batch(&noop).unwrap().changed_cells,0);assert_eq!(o.budget(),before);assert_eq!(o.pending_ticket(),Some(t));checks+=2;
        let receipt=o.edit_batch(&edits).unwrap();assert_eq!((receipt.changed_cells,receipt.changed_sections),(2,2));
        assert_eq!(o.pending_ticket(),None);assert_eq!(o.owner_memory().staged_payloads,0);
        let after=o.budget();assert_eq!((after.current_bytes,after.current_slots,after.current_jobs),(n*HOT_BYTES+2*WIRE_BYTES,n+2,2));
        assert!(o.stage(&j1).is_err()&&o.stage(&j2).is_err());assert_eq!(o.budget(),after);
        for key in f.keys(){let v=o.view(key).unwrap();for i in 0..4096{assert_eq!(v.cells[i],if key==old&&i==4095||key==next&&i==0{raw}else{0});exact+=1}}
        assert!(o.begin(target).is_err());assert_eq!(o.budget(),after);checks+=3;
        // Keep live old encoded leases across owner teardown; their
        // reservation persists until actual worker value drops.
        drop(o);assert_eq!((observer.stats().current_bytes,observer.stats().current_jobs),(2*WIRE_BYTES,2));
        drop(j2);assert_eq!((observer.stats().current_bytes,observer.stats().current_jobs),(WIRE_BYTES,1));
        drop(j1);assert_eq!((observer.stats().current_bytes,observer.stats().current_jobs),(0,0));checks+=3;
    }
    println!("PASS budgeted batch actual owner: {checks} reservation/stale/drop gates; {exact} exact cells, 3 sizes incl392; live canceled workers charged through actual Drop");
}
