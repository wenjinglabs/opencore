use super::*;
fn id()->Identity{Identity{seed:13,generator:[1;32],registry:[2;32],world:[3;16]}}
fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z).wrapping_add(i32::from(k.cell))&7)as u8}
fn key(s:usize,i:usize)->Key{Key{x:s as i32-64,z:(s as i32).rem_euclid(7)-3,cell:(i*31)as u16}}
fn lim(n:usize,peak:usize)->Limits{Limits{entries:n,peak_backing:peak}}
fn grow(d:&mut AdaptiveDelta,from:usize,to:usize){
    for s in 0..128{for i in from..to{let k=key(s,i);let b=base(id(),k);assert_eq!(d.edit(d.revision(),k,b,(b+1)%8,&base),Ok(true))}}
}
fn revert(d:&mut AdaptiveDelta,from:usize,to:usize){
    for s in 0..128{for i in from..to{let k=key(s,i);let b=base(id(),k);let v=d.get(k,&base).unwrap();assert_ne!(v,b);assert_eq!(d.edit(d.revision(),k,v,b,&base),Ok(true))}}
}
fn snap(d:&AdaptiveDelta)->(Representation,Identity,u64,usize,usize,Vec<u8>){
    (d.representation(),d.identity(),d.revision(),d.len(),d.backing(),d.encode(&base).unwrap())
}
fn boundary(d:AdaptiveDelta,p:BoundaryPolicy,reserved:usize)->(AdaptiveDelta,BoundaryReport){
    let before=snap(&d);let(d,r)=d.select_at_boundary(p,reserved);let after=snap(&d);
    assert_eq!((before.1,before.2,before.3,&before.5),(after.1,after.2,after.3,&after.5));
    if r.reason!=BoundaryReason::Switched{assert_eq!(before,after)}
    else{
        assert_ne!(before.0,after.0);assert_eq!(r.old_backing,before.4);assert_eq!(r.new_backing,after.4);
        assert_eq!(r.actual_conversion_peak,Some(before.4+after.4+reserved));assert!((after.4 as u128)*100<=(before.4 as u128)*(100-u128::from(p.min_saving_percent)));
    }(d,r)
}
#[test]fn sparse_dense_hysteresis_and_exact_both_directions(){
    let p=BoundaryPolicy::default();let mut d=AdaptiveDelta::new_flat(id(),lim(MAX_ENTRIES,2*1024*1024)).unwrap();
    grow(&mut d,0,1);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::DensityGate);
    grow(&mut d,1,7);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::DensityGate);
    grow(&mut d,7,8);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::Switched);assert_eq!(d.representation(),Representation::Grouped);
    revert(&mut d,5,8);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::DensityGate);
    grow(&mut d,5,7);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::DensityGate);
    grow(&mut d,7,128);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::DensityGate);
    revert(&mut d,1,128);let(mut d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::Switched);assert_eq!(d.representation(),Representation::Flat);
    let(d,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::DensityGate);
    for s in 0..128{let k=key(s,0);let b=base(id(),k);assert_eq!(d.get(k,&base),Ok((b+1)%8));assert_eq!(d.materialize(k.x,k.z,&base).unwrap()[k.cell as usize],(b+1)%8);}
}
#[test]fn exact_old_new_and_caller_wire_cap_refusal_both_directions(){
    let p=BoundaryPolicy::default();
    let(mut a,wire_len)={
        // Enough for flat growth and held wire, but not all simultaneous
        // flat+new grouped+wire. Compute exact earlier layout via ample.
        let mut d=AdaptiveDelta::new_flat(id(),lim(MAX_ENTRIES,1024*1024)).unwrap();grow(&mut d,0,8);
        let old=d.backing();let target=group_bytes(128).unwrap()+local_bytes(1024).unwrap();let wire=d.encode(&base).unwrap();let cap=old+target+wire.capacity()-1;
        let mut a=AdaptiveDelta::new_flat(id(),lim(MAX_ENTRIES,cap)).unwrap();grow(&mut a,0,8);(a,wire.capacity())
    };
    let old=snap(&a);let(a2,r)=boundary(a,p,wire_len);a=a2;assert_eq!(r.reason,BoundaryReason::Refused(Error::Budget));assert_eq!(snap(&a),old);
    let(a,r)=boundary(a,p,0);assert_eq!(r.reason,BoundaryReason::Switched);
    // Reverse with one remaining per group, dense local high-water.
    let mut tmp=AdaptiveDelta::Grouped(MutableGrouped::new(id(),lim(MAX_ENTRIES,1024*1024)).unwrap());
    grow(&mut tmp,0,8);revert(&mut tmp,1,8);
    let old=tmp.backing();let target=bytes(128).unwrap();let wire=tmp.encode(&base).unwrap();
    let cap=old+target+wire.capacity()-1;
    let mut g=AdaptiveDelta::Grouped(MutableGrouped::new(id(),lim(MAX_ENTRIES,cap)).unwrap());grow(&mut g,0,8);revert(&mut g,1,8);
    let snap_before=snap(&g);let(g,r)=boundary(g,p,wire.capacity());assert_eq!(r.reason,BoundaryReason::Refused(Error::Budget));assert_eq!(snap(&g),snap_before);
    let(g,r)=boundary(g,p,0);assert_eq!(r.reason,BoundaryReason::Switched);assert_eq!(g.representation(),Representation::Flat);
    assert_eq!(a.representation(),Representation::Grouped);
}
#[test]fn invalid_policy_no_gain_external_cap_and_prepared_no_auto_switch(){
    let mut d=AdaptiveDelta::new_flat(id(),lim(MAX_ENTRIES,1024*1024)).unwrap();grow(&mut d,0,8);
    let p=BoundaryPolicy::default();let(d,r)=boundary(d,BoundaryPolicy{enter_group_min_avg:4,exit_to_flat_max_avg:4,min_saving_percent:25},0);assert_eq!(r.reason,BoundaryReason::InvalidPolicy);
    let(d,r)=boundary(d,BoundaryPolicy{min_saving_percent:99,..p},0);assert_eq!(r.reason,BoundaryReason::NoGain);
    let(mut d,r)=boundary(d,p,usize::MAX);assert_eq!(r.reason,BoundaryReason::Refused(Error::Budget));
    let k=key(0,8);let b=base(id(),k);let old=snap(&d);let plan=d.prepare_edit(d.revision(),k,b,(b+1)%8,&base).unwrap();assert!(plan.changed());drop(plan);assert_eq!(snap(&d),old);
    assert_eq!(d.prepare_edit(d.revision(),k,b,(b+1)%8,&base).unwrap().commit(),true);assert_eq!(d.representation(),Representation::Flat);
    let(mut g,r)=boundary(d,p,0);assert_eq!(r.reason,BoundaryReason::Switched);
    let k=key(0,8);let v=g.get(k,&base).unwrap();let b=base(id(),k);
    assert!(g.prepare_edit(g.revision(),k,v,b,&base).unwrap().commit());assert_eq!(g.representation(),Representation::Grouped);
}
#[test]fn randomized_lifecycle_exact_flat_reference_and_switches(){
    let lim=lim(MAX_ENTRIES,4*1024*1024);let mut flat=Delta::new(id(),lim).unwrap();let mut a=AdaptiveDelta::new_flat(id(),lim).unwrap();
    let p=BoundaryPolicy::default();let mut switches=0;let mut h=0x1119aacde57u64;
    for cycle in 0..6{
        let mut keys=Vec::new();for s in 0..128{for i in 0..32{keys.push(key(s,i))}}
        for i in (1..keys.len()).rev(){h=h.wrapping_mul(6364136223846793005).wrapping_add(1);keys.swap(i,(h%(i as u64+1))as usize)}
        for &k in &keys{
            let b=base(id(),k);let v=(b+1)%8;let before=flat.get(k,&base).unwrap();
            assert_eq!(a.edit(a.revision(),k,before,v,&base),flat.edit(flat.revision(),k,before,v,&base));
        }
        let wire=flat.encode(&base).unwrap();assert_eq!(a.encode(&base).unwrap(),wire);
        let (d,r)=boundary(a,p,wire.capacity());a=d;switches+=usize::from(r.reason==BoundaryReason::Switched);
        assert_eq!(a.encode(&base).unwrap(),wire);
        for &k in &keys{if k.cell!=0{
            let before=flat.get(k,&base).unwrap();let b=base(id(),k);
            assert_eq!(a.edit(a.revision(),k,before,b,&base),flat.edit(flat.revision(),k,before,b,&base));
        }}
        assert_eq!(flat.encode(&base).unwrap(),a.encode(&base).unwrap());
        let (d,r)=boundary(a,p,0);a=d;switches+=usize::from(r.reason==BoundaryReason::Switched);
        assert_eq!(a.revision(),flat.revision());
        let s=(cycle*21)%128;let k=key(s,0);assert_eq!(flat.materialize(k.x,k.z,&base),a.materialize(k.x,k.z,&base));
    }
    assert_eq!(switches,12);assert_eq!(a.representation(),Representation::Flat);
}
