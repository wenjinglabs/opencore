use super::*;
use std::collections::BTreeMap;
fn k(x:i32,y:i32,z:i32)->Key{Key{x,y,z}}
fn f(r:u8,h:u8,x:i32,y:i32,z:i32)->Frame{Frame::new(Shape::new(r,h).unwrap(),x,z,y).unwrap()}
fn maxlim(frame:Frame)->OwnerLimits{lim(frame,frame.shape.count())}
fn lim(frame:Frame,extra:usize)->OwnerLimits{let n=frame.shape.count()+extra;OwnerLimits{max_payloads:n+1,max_payload_bytes:n*HOT_BYTES+codec::MAX_BYTES}}
fn raw(key:Key)->[u16;HOT_CELLS]{
    let mut a=[0;HOT_CELLS];if (key.x+key.y+key.z).rem_euclid(3)==0{return a}
    for(i,v)in a.iter_mut().enumerate(){*v=match i%11{0=>256,1=>3,2=>2,3=>1,_=>0}}
    a[0]=((key.x^key.y^key.z)&7)as u16;a
}
fn cold(r:&Registry,key:Key)->ColdSection{ColdSection::encode(r,r.fingerprint(),owned_origin(key),&raw(key)).unwrap()}
fn init<'a>(r:&'a Registry,frame:Frame,l:OwnerLimits)->PayloadOwner<'a>{let cs:Vec<_>=frame.keys().map(|key|cold(r,key)).collect();let inps:Vec<_>=cs.iter().map(|x|x.bytes()).collect();PayloadOwner::new(r,frame,l,&inps).unwrap()}
fn fill(o:&mut PayloadOwner<'_>,r:&Registry,t:Ticket){let incoming=o.incoming(t).unwrap().to_vec();for key in incoming{o.stage(t,key,cold(r,key).bytes()).unwrap()}}
fn equal(o:&PayloadOwner<'_>,model:&BTreeMap<Key,(Entry,Box<[u16;HOT_CELLS]>)>){
    assert_eq!(o.memory().resident_payloads,model.len());for(key,(stamp,x))in model{let v=o.view(*key).unwrap();assert_eq!(v.stamp,*stamp);assert_eq!(v.cells,x.as_ref());assert_eq!(o.view_cells(*key),Some(x.as_ref()));}
}
#[test]fn actual_mcc1_all_shapes_and_signed_seams(){
    let r=Registry::new(&["native_demo:tile"]).unwrap();
    for (rad,h)in [(0,1),(0,8),(1,2),(3,8)]{
        for (x,y,z)in [(-1,-2,-2),(1_875_000-i32::from(rad),63-i32::from(h)+1,-1_875_000+i32::from(rad))]{
            let frame=f(rad,h,x,y,z);let o=init(&r,frame,maxlim(frame));assert_eq!(o.memory().resident_payloads,frame.shape.count());
            for key in frame.keys(){let a=raw(key);let v=o.view(key).unwrap();assert_eq!(v.origin,owned_origin(key));assert_eq!(v.cells,&a);assert_eq!(v.fingerprint,r.fingerprint());
                let [ox,oy,oz]=v.origin;for i in [0,1,15,16,255,256,4095]{assert_eq!(o.cell(key,i),Ok(Some(a[i])));assert_eq!(o.block_cell(ox+i as i32%16,oy+i as i32/256,oz+(i as i32/16)%16),Some(a[i]));}
                assert_eq!(o.view_cells(k(key.x+frame.shape.side(),key.y,key.z)),None);assert_eq!(o.view_cells(k(key.x,key.y+i32::from(h),key.z)),None);
            }
            for z in [i32::MIN,i32::MAX]{assert_eq!(o.block_cell(z,z,z),None)}assert_eq!(o.cell(k(0,0,0),4096),Err(OwnerError::Index));
        }
    }
}
#[test]fn incomplete_foreign_crc_and_origin_stage_atomic(){
    let r=Registry::new(&["native_demo:tile"]).unwrap();let r2=Registry::new(&["native_demo:other"]).unwrap();let frame=f(1,2,-1,-3,1);
    let files:Vec<_>=frame.keys().map(|key|cold(&r,key)).collect();let mut inputs:Vec<_>=files.iter().map(|x|x.bytes()).collect();
    let a=inputs[0];inputs[0]=inputs[1];assert!(matches!(PayloadOwner::new(&r,frame,maxlim(frame),&inputs),Err(OwnerError::Origin)));inputs[0]=a;
    let mut corrupt=a.to_vec();*corrupt.last_mut().unwrap()^=1;inputs[0]=&corrupt;assert!(matches!(PayloadOwner::new(&r,frame,maxlim(frame),&inputs),Err(OwnerError::Codec(codec::Error::Checksum))));
    let mut o=init(&r,frame,maxlim(frame));let mut other=init(&r,frame,maxlim(frame));let target=f(1,2,-1,-2,1);let t=o.begin(target).unwrap();let foreign=other.begin(target).unwrap();let keys=o.incoming(t).unwrap().to_vec();
    assert_eq!(o.commit(t),Err(OwnerError::Incomplete));let first=keys[0];assert_eq!(o.stage(foreign,first,cold(&r,first).bytes()),Err(OwnerError::Stale));
    assert_eq!(o.stage(t,first,cold(&r,keys[1]).bytes()),Err(OwnerError::Origin));assert_eq!(o.stage(t,first,cold(&r2,first).bytes()),Err(OwnerError::Codec(codec::Error::RegistryMismatch)));
    for &key in &keys[..keys.len()-1]{o.stage(t,key,cold(&r,key).bytes()).unwrap();assert_eq!(o.stage(t,key,cold(&r,key).bytes()),Err(OwnerError::Duplicate));assert_eq!(o.view_cells(key),None)}
    let last=*keys.last().unwrap();let mut b=cold(&r,last).bytes().to_vec();*b.last_mut().unwrap()^=0x80;assert_eq!(o.stage(t,last,&b),Err(OwnerError::Codec(codec::Error::Checksum)));
    assert_eq!(o.pending_ticket(),Some(t));assert_eq!(o.frame(),frame);assert_eq!(o.memory().staged_payloads,keys.len()-1);assert_eq!(o.commit(t),Err(OwnerError::Incomplete));
    o.stage(t,last,cold(&r,last).bytes()).unwrap();let retained=k(-1,-2,1);let stamp=o.entry(retained).unwrap();o.commit(t).unwrap();assert_eq!(o.entry(retained),Some(stamp));assert_eq!(o.frame(),target);assert_eq!(o.memory().staged_payloads,0);assert_eq!(o.entry(last).unwrap().revision,1);assert_eq!(o.stage(t,last,cold(&r,last).bytes()),Err(OwnerError::Stale));
}
#[test]fn capacity_supersession_and_early_failure_preserves_authority(){
    let r=Registry::new(&["native_demo:tile"]).unwrap();let frame=f(1,2,0,-2,0);let target=f(1,2,0,-1,0);let n=frame.shape.count();let additional=9;
    let files:Vec<_>=frame.keys().map(|key|cold(&r,key)).collect();let inputs:Vec<_>=files.iter().map(|x|x.bytes()).collect();let mut l=lim(frame,0);l.max_payload_bytes-=1;
    assert!(matches!(PayloadOwner::new(&r,frame,l,&inputs),Err(OwnerError::Budget)));
    let mut cap=lim(frame,additional);cap.max_payload_bytes-=1;let mut o=init(&r,frame,cap);assert_eq!(o.begin(target),Err(OwnerError::Budget));assert_eq!(o.pending_ticket(),None);
    let mut o=init(&r,frame,lim(frame,additional));let t=o.begin(target).unwrap();let first=o.incoming(t).unwrap()[0];o.stage(t,first,cold(&r,first).bytes()).unwrap();
    assert_eq!(o.begin(f(1,2,0,-3,0)),Err(OwnerError::Budget));assert_eq!(o.pending_ticket(),Some(t));assert_eq!(o.memory().staged_payloads,1);
    for key in o.incoming(t).unwrap().to_vec().into_iter().skip(1){o.stage(t,key,cold(&r,key).bytes()).unwrap()}
    o.commit(t).unwrap();let m=o.memory();assert_eq!(m.peak_reserved_payloads,n+additional+1);assert_eq!(m.peak_reserved_bytes,(n+additional)*HOT_BYTES+codec::MAX_BYTES);assert_eq!(m.peak_retained_bytes,(n+additional)*HOT_BYTES);
    let mut full=init(&r,frame,maxlim(frame));let a=full.begin(target).unwrap();let key=full.incoming(a).unwrap()[0];full.stage(a,key,cold(&r,key).bytes()).unwrap();
    assert_eq!(full.begin(f(1,2,100,0,100)),Err(OwnerError::Budget));assert_eq!(full.pending_ticket(),Some(a));let b=full.begin(f(1,2,0,-3,0)).unwrap();assert_eq!(full.cancel(a),Err(OwnerError::Stale));assert_eq!(full.memory().staged_payloads,0);full.cancel(b).unwrap();assert_eq!(full.frame(),frame);
}
#[test]fn current_stamp_registry_pin_and_exact_save_readback(){
    let r=Registry::new(&["native_demo:tile"]).unwrap();let r2=Registry::new(&["native_demo:other"]).unwrap();let frame=f(1,3,-1,-3,3);let mut o=init(&r,frame,maxlim(frame));let key=k(-1,-3,3);let old=o.entry(key).unwrap();let initial=o.snapshot(old).unwrap();let prev=o.cell(key,0).unwrap().unwrap();let v=o.bound_line("native_demo:tile").unwrap();let t=o.begin(f(1,3,-1,-2,3)).unwrap();
    assert_eq!(o.edit(old,0,prev,BoundCode{fingerprint:r2.fingerprint(),raw:256}),Err(OwnerError::RegistryMismatch));assert_eq!(o.edit(old,0,prev,BoundCode{fingerprint:r.fingerprint(),raw:255}),Err(OwnerError::UnknownCode));assert_eq!(o.edit(old,0,prev.wrapping_add(1),v),Err(OwnerError::CurrentMismatch));assert_eq!(o.pending_ticket(),Some(t));
    let same=BoundCode{fingerprint:r.fingerprint(),raw:prev};assert_eq!(o.edit(old,0,prev,same),Ok(old));assert_eq!(o.pending_ticket(),Some(t));
    let changed=o.edit(old,0,prev,v).unwrap();assert!(changed.dirty);assert_eq!(changed.revision,old.revision+1);assert_eq!(o.pending_ticket(),None);assert_eq!(o.cell(key,0),Ok(Some(v.raw)));assert_eq!(o.commit(t),Err(OwnerError::Stale));assert_eq!(o.edit(old,0,prev,v),Err(OwnerError::Stale));assert_eq!(o.begin(f(1,3,-1,-2,3)),Err(Error::Dirty.into()));
    assert_eq!(o.acknowledge_saved(changed,initial.bytes()),Err(OwnerError::SaveMismatch));assert_eq!(o.entry(key),Some(changed));let readback=o.snapshot(changed).unwrap();assert_eq!(o.entry(key),Some(changed));let clean=o.acknowledge_saved(changed,readback.bytes()).unwrap();assert!(!clean.dirty);assert_eq!(clean.revision,changed.revision);assert_ne!(clean.metadata_revision,changed.metadata_revision);
    let pinned=o.set_pin(clean,true).unwrap();assert_eq!(o.begin(f(1,3,-1,-2,3)),Err(Error::Pinned.into()));assert_eq!(o.set_pin(clean,false),Err(OwnerError::Stale));let released=o.set_pin(pinned,false).unwrap();assert_eq!(o.acknowledge_saved(released,readback.bytes()),Ok(released));
    let t=o.begin(f(1,3,-1,-2,3)).unwrap();fill(&mut o,&r,t);o.commit(t).unwrap();assert_eq!(o.view_cells(key),None);let t=o.begin(frame).unwrap();fill(&mut o,&r,t);o.commit(t).unwrap();assert_ne!(o.entry(key).unwrap().generation,released.generation);assert_eq!(o.edit(released,0,v.raw,same),Err(OwnerError::Stale));
}
#[test]fn randomized_3d_owner_exact_payload_and_retained_stamps(){
    let r=Registry::new(&["native_demo:tile"]).unwrap();let mut frame=f(1,3,-2,-3,1);let mut o=init(&r,frame,maxlim(frame));
    let mut model:BTreeMap<_,_>=frame.keys().map(|key|(key,(o.entry(key).unwrap(),Box::new(raw(key))))).collect();let mut seed=781281u32;
    for t in 0..96{
        seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;let key=*model.keys().nth((seed as usize)%model.len()).unwrap();let at=(seed as usize>>8)%4096;
        let (old,a)=model.get_mut(&key).unwrap();let prev=a[at];let code=if prev==256{0}else{256};let e=o.edit(*old,at,prev,BoundCode{fingerprint:r.fingerprint(),raw:code}).unwrap();assert!(e.dirty);a[at]=code;*old=e;
        let bytes=o.snapshot(e).unwrap();let clean=o.acknowledge_saved(e,bytes.bytes()).unwrap();*old=clean;
        equal(&o,&model);
        let next=if t%17==0{f(1,3,100+t,-60,100-t)}else{f(1,3,frame.x+(seed%3)as i32-1,(frame.y+1).min(61),frame.z+(seed/3%3)as i32-1)};
        if next==frame{assert_eq!(o.begin(next),Err(Error::NoChange.into()));continue}let ticket=o.begin(next).unwrap();let keys=o.incoming(ticket).unwrap().to_vec();assert_eq!(keys,next.keys().filter(|&key|!frame.contains(key)).collect::<Vec<_>>());
        fill(&mut o,&r,ticket);equal(&o,&model);for &key in &keys{assert_eq!(o.view_cells(key),None)}o.commit(ticket).unwrap();model.retain(|key,_|next.contains(*key));for key in keys{model.insert(key,(o.entry(key).unwrap(),Box::new(raw(key))));}frame=next;equal(&o,&model);
    }
}
