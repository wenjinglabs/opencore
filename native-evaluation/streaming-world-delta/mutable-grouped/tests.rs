use super::*;
use std::collections::BTreeMap;
fn id()->Identity{Identity{seed:-123,generator:[23;32],registry:[172;32],world:[19;16]}}
fn base(id:Identity,k:Key)->u8{(id.seed.wrapping_add(k.x.wrapping_mul(31)).wrapping_add(k.z.wrapping_mul(7)).wrapping_add(i32::from(k.cell))&7)as u8}
fn lim(n:usize)->Limits{Limits{entries:n,peak_backing:4*1024*1024}}
fn k(x:i32,z:i32,cell:u16)->Key{Key{x,z,cell}}
fn change(d:&mut MutableGrouped,key:Key)->bool{
    let v=d.get(key,&base).unwrap();d.edit(d.revision(),key,v,(v+1)%8,&base).unwrap()
}
fn snap(g:&MutableGrouped)->(u64,GroupBacking,Vec<Entry>){(g.revision(),g.memory(),g.iter_entries().collect())}
fn shape(g:&MutableGrouped){
    assert_eq!(g.len(),g.groups.iter().map(|x|x.cells.len()).sum::<usize>());
    assert_eq!(g.local_bytes,g.groups.iter().map(|x|x.cells.capacity()*size_of::<Local>()).sum::<usize>());
    assert!(g.backing()<=g.limits.peak_backing&&g.count<=g.limits.entries&&g.groups.capacity()<=g.limits.entries);
    assert!(g.groups.windows(2).all(|w|(w[0].x,w[0].z)<(w[1].x,w[1].z)));
    for x in &g.groups{
        assert!(!x.cells.is_empty()&&x.cells.capacity()<=CELLS.min(g.limits.entries));
        assert!(x.cells.windows(2).all(|w|w[0].cell<w[1].cell));
        for e in &x.cells{let key=k(x.x,x.z,e.cell);assert!(key.valid()&&known(e.base)&&known(e.value)&&e.base!=e.value);assert_eq!(e.base,base(id(),key));}
    }
}
fn same(a:&Delta,b:&MutableGrouped){
    assert_eq!(a.identity(),b.identity());assert_eq!(a.revision(),b.revision());
    assert_eq!(a.entries(),b.iter_entries().collect::<Vec<_>>());shape(b);
}
#[test]fn exact_prepare_growth_byte_boundaries_abort_and_revert(){
    assert_eq!(size_of::<Local>(),4);
    let one=group_bytes(1).unwrap()+local_bytes(1).unwrap();
    let key=k(-1,2,10);let key2=k(-1,2,11);let other=k(1,-2,0);
    let mut g=MutableGrouped::new(id(),Limits{entries:16,peak_backing:one-1}).unwrap();
    let b=base(id(),key);let before=snap(&g);
    assert_eq!(g.edit(1,key,b,(b+1)%8,&base),Err(Error::Budget));assert_eq!(snap(&g),before);
    let mut g=MutableGrouped::new(id(),Limits{entries:16,peak_backing:one+local_bytes(2).unwrap()-1}).unwrap();
    assert!(change(&mut g,key));assert_eq!(g.backing(),one);
    let before=snap(&g);let b=base(id(),key2);
    assert_eq!(g.edit(g.revision(),key2,b,(b+1)%8,&base),Err(Error::Budget));assert_eq!(snap(&g),before);
    let mut g=MutableGrouped::new(id(),Limits{entries:16,peak_backing:one+local_bytes(2).unwrap()}).unwrap();
    assert!(change(&mut g,key));let before=snap(&g);
    let plan=g.prepare_edit(g.revision(),key2,b,(b+1)%8,&base).unwrap();assert!(plan.changed());assert_eq!(plan.staged_backing(),local_bytes(2).unwrap());drop(plan);
    assert_eq!(snap(&g),before);let plan=g.prepare_edit(g.revision(),key2,b,(b+1)%8,&base).unwrap();assert!(plan.commit());
    assert_eq!(g.backing(),group_bytes(1).unwrap()+local_bytes(2).unwrap());
    let next=one+group_bytes(2).unwrap()+local_bytes(1).unwrap();
    let mut g=MutableGrouped::new(id(),Limits{entries:16,peak_backing:next-1}).unwrap();assert!(change(&mut g,key));
    let before=snap(&g);let b=base(id(),other);assert_eq!(g.edit(g.revision(),other,b,(b+1)%8,&base),Err(Error::Budget));assert_eq!(snap(&g),before);
    let mut g=MutableGrouped::new(id(),Limits{entries:16,peak_backing:next}).unwrap();assert!(change(&mut g,key));
    let before=snap(&g);let plan=g.prepare_edit(g.revision(),other,b,(b+1)%8,&base).unwrap();assert_eq!(plan.staged_backing(),group_bytes(2).unwrap()+local_bytes(1).unwrap());drop(plan);
    assert_eq!(snap(&g),before);assert!(change(&mut g,other));assert_eq!(g.memory().sections,2);
    for &k in &[key,other]{
        let v=g.get(k,&base).unwrap();let b=base(id(),k);assert!(g.edit(g.revision(),k,v,b,&base).unwrap());
    }
    assert_eq!(g.len(),0);assert_eq!(g.memory().local_bytes,0);assert_eq!(g.memory().sections,0);let rev=g.revision();
    assert!(g.release_empty());assert_eq!(g.backing(),0);assert_eq!(g.revision(),rev);shape(&g);
}
#[test]fn direct_decode_wire_identity_errors_and_flat_no_gain(){
    let mut a=Delta::new(id(),lim(MAX_ENTRIES)).unwrap();let mut g=MutableGrouped::new(id(),lim(MAX_ENTRIES)).unwrap();
    for x in [-MAX_KEY,-1,0,MAX_KEY]{for z in [-MAX_KEY,-3,MAX_KEY]{for i in [0,1,127,4095]{
        let key=k(x,z,i);let b=base(id(),key);assert_eq!(a.edit(a.revision(),key,b,(b+1)%8,&base),g.edit(g.revision(),key,b,(b+1)%8,&base));
    }}}
    same(&a,&g);let wire=a.encode(&base).unwrap();assert_eq!(g.encode(&base).unwrap(),wire);
    let q=MutableGrouped::decode(&wire,id(),lim(MAX_ENTRIES),&base).unwrap();same(&a,&q);assert_eq!(q.encode(&base).unwrap(),wire);
    for s in &g.groups{assert_eq!(a.materialize(s.x,s.z,&base).unwrap(),g.materialize(s.x,s.z,&base).unwrap())}
    // Exact input-inclusive direct decode backing cap.
    let cap=wire.len()+q.backing();
    let low=Limits{entries:MAX_ENTRIES,peak_backing:cap-1};assert!(matches!(MutableGrouped::decode(&wire,id(),low,&base),Err(Error::Budget)));
    assert_eq!(MutableGrouped::decode(&wire,id(),Limits{entries:MAX_ENTRIES,peak_backing:cap},&base).unwrap().backing(),q.backing());
    let err=|b:&[u8],identity:Identity|{let flat=Delta::decode(b,identity,lim(MAX_ENTRIES),&base).err();let grouped=MutableGrouped::decode(b,identity,lim(MAX_ENTRIES),&base).err();assert_eq!(flat,grouped)};
    err(&wire,Identity{world:[20;16],..id()});err(&wire,Identity{registry:[21;32],..id()});err(&wire,Identity{generator:[22;32],..id()});err(&wire,Identity{seed:0,..id()});
    for len in [0,1,HEAD-1,wire.len()-1]{err(&wire[..len],id());}
    let repair=|b:&mut Vec<u8>|{let n=b.len();let crc=crc::checksum(&b[..n-4]);b[n-4..].copy_from_slice(&crc.to_le_bytes())};
    for i in 0..wire.len(){
        if i%3!=0{continue}
        let mut x=wire.clone();x[i]^=7;err(&x,id());
        if i<x.len()-4{repair(&mut x);err(&x,id())}
    }
    let mut rev=wire.clone();rev[92..100].copy_from_slice(&u64::MAX.to_le_bytes());repair(&mut rev);
    let mut b=MutableGrouped::decode(&rev,id(),lim(MAX_ENTRIES),&base).unwrap();
    let key=a.entries()[0].key;let now=b.get(key,&base).unwrap();let pre=snap(&b);
    assert_eq!(b.edit(u64::MAX,key,now,(now+1)%8,&base),Err(Error::Revision));assert_eq!(snap(&b),pre);
    assert_eq!(b.edit(u64::MAX,key,now,now,&base),Ok(false));
    // Sparse metadata can be a loss: exactly-sized flat decoded source
    // one edit per section refuses conversion and returns old ownership.
    let mut a=Delta::new(id(),lim(128)).unwrap();for x in -64..64{let key=k(x,0,1);let v=base(id(),key);a.edit(a.revision(),key,v,(v+1)%8,&base).unwrap();}
    let w=a.encode(&base).unwrap();let a=Delta::decode(&w,id(),lim(128),&base).unwrap();let original=a.backing();
    let (a,e)=MutableGrouped::from_flat(a).err().unwrap();assert_eq!(e,Error::Budget);assert_eq!(a.backing(),original);assert_eq!(a.encode(&base).unwrap(),w);
}
#[test]fn maximum_and_grouped_conversion_wire_and_peak(){
    let mut a=Delta::new(id(),lim(MAX_ENTRIES)).unwrap();let mut g=MutableGrouped::new(id(),lim(MAX_ENTRIES)).unwrap();
    for i in 0..MAX_ENTRIES{
        let key=k((i/CELLS)as i32-2,-7,(i%CELLS)as u16);let b=base(id(),key);
        assert_eq!(a.edit(a.revision(),key,b,(b+1)%8,&base),g.edit(g.revision(),key,b,(b+1)%8,&base));
    }
    same(&a,&g);let key=k(2,-7,0);let b=base(id(),key);assert_eq!(g.edit(g.revision(),key,b,(b+1)%8,&base),Err(Error::Budget));
    let w=a.encode(&base).unwrap();let flat_size=a.backing();
    let grouped=MutableGrouped::from_flat(a).ok().unwrap();assert!(grouped.backing()<flat_size);assert_eq!(grouped.encode(&base).unwrap(),w);assert_eq!(grouped.len(),MAX_ENTRIES);
    let requested=grouped.backing();let flat_cap=flat_size+requested-1;
    // Source flat itself decodes within this cap only if wire+flat fit;
    // construct exact small flat using edits with cap old+growth.
    let mut small=Delta::new(id(),Limits{entries:16,peak_backing:8*size_of::<Entry>()+group_bytes(1).unwrap()+local_bytes(8).unwrap()-1}).unwrap();
    for i in 0..8{let key=k(0,0,i);let b=base(id(),key);small.edit(small.revision(),key,b,(b+1)%8,&base).unwrap();}
    let before=small.entries().to_vec();let rev=small.revision();let size=small.backing();
    let (small,e)=MutableGrouped::from_flat(small).err().unwrap();assert_eq!(e,Error::Budget);assert_eq!(small.entries(),before);assert_eq!(small.revision(),rev);assert_eq!(small.backing(),size);
    assert!(flat_cap>requested);
}
fn r(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>29)}
#[test]fn random_exact_prepared_abort_and_btree_oracle_128_sections(){
    let mut a=Delta::new(id(),lim(8192)).unwrap();let mut g=MutableGrouped::new(id(),lim(8192)).unwrap();
    let mut map=BTreeMap::<Key,u8>::new();let mut h=0x94e51ab92387_u64;let mut rev=1;
    for t in 0..120000{
        let x=r(&mut h);let s=(x%128)as i32-64;let key=k(s,s.rem_euclid(7)-3,((x>>13)%256)as u16);
        let b=base(id(),key);let current=*map.get(&key).unwrap_or(&b);
        let value=match t%9{0=>b,1=>current,_=>((x>>31)%8)as u8};
        let want_rev=if t%23==0{rev-1}else{rev};
        let before=if t%37==0{(current+1)%8}else{current};
        let expected=if want_rev!=rev||before!=current{Err(Error::Stale)}else if current==value{Ok(false)}else if value!=b&&!map.contains_key(&key)&&map.len()==8192{Err(Error::Budget)}else{Ok(true)};
        if t%11==0{
            let old=snap(&g);let cap=g.backing();let limit=g.limits.peak_backing;let p=g.prepare_edit(want_rev,key,before,value,&base);
            match p{Ok(p)=>{assert_eq!(Ok(p.changed()),expected);assert!(cap+p.staged_backing()<=limit);drop(p)},Err(e)=>assert_eq!(Err(e),expected)}
            assert_eq!(snap(&g),old);
        }else{
            assert_eq!(a.edit(want_rev,key,before,value,&base),expected);
            let got=if t%2==0{g.edit(want_rev,key,before,value,&base)}else{g.prepare_edit(want_rev,key,before,value,&base).map(PreparedGroupedEdit::commit)};
            assert_eq!(got,expected);
            if expected==Ok(true){rev+=1;if value==b{map.remove(&key);}else{map.insert(key,value);}}
        }
        assert_eq!(g.revision(),rev);assert_eq!(g.get(key,&base),Ok(*map.get(&key).unwrap_or(&b)));assert_eq!(a.get(key,&base),g.get(key,&base));
        if t%211==0{
            same(&a,&g);assert_eq!(g.len(),map.len());
            for (e,(k,v)) in g.iter_entries().zip(&map){assert_eq!((e.key,e.value,e.base),(*k,*v,base(id(),*k)))}
            let w=a.encode(&base).unwrap();assert_eq!(g.encode(&base).unwrap(),w);let q=MutableGrouped::decode(&w,id(),lim(8192),&base).unwrap();same(&a,&q);
            let s=(t%128)as i32-64;let z=s.rem_euclid(7)-3;assert_eq!(a.materialize(s,z,&base).unwrap(),g.materialize(s,z,&base).unwrap());
        }
    }same(&a,&g);
}
#[test]fn same_error_precedence_base_validation_and_materialize(){
    let mut a=Delta::new(id(),lim(32)).unwrap();let mut g=MutableGrouped::new(id(),lim(32)).unwrap();
    let key=k(-7,9,4040);let b=base(id(),key);let v=(b+1)%8;
    assert_eq!(a.edit(1,key,b,v,&base),g.edit(1,key,b,v,&base));let old=snap(&g);
    let wrong=|id,k|(base(id,k)+1)%8;let unknown=|_:Identity,_:Key|8;
    assert_eq!(a.get(key,&wrong),g.get(key,&wrong));assert_eq!(g.get(key,&wrong),Err(Error::Base));
    assert_eq!(g.edit(g.revision(),key,v,b,&wrong),Err(Error::Base));
    assert_eq!(a.edit(a.revision(),key,v,b,&unknown),g.edit(g.revision(),key,v,b,&unknown));
    let invalid=k(i32::MAX,0,4096);
    assert_eq!(g.edit(g.revision()-1,invalid,8,8,&unknown),Err(Error::Stale));
    assert_eq!(g.edit(g.revision(),invalid,8,8,&unknown),Err(Error::State));
    assert_eq!(g.edit(g.revision(),invalid,0,0,&unknown),Err(Error::Bounds));
    assert_eq!(g.edit(g.revision(),key,b,v,&base),Err(Error::Stale));
    assert_eq!(g.materialize(key.x,key.z,&wrong),Err(Error::Base));assert_eq!(g.materialize(key.x,key.z,&unknown),Err(Error::Base));
    assert_eq!(g.encode(&wrong),Err(Error::Base));assert_eq!(snap(&g),old);same(&a,&g);
}
