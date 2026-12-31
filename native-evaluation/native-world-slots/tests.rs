#![allow(dead_code)]
#[path="slots.rs"]mod slots;
use slots::*;
const DEMO:&str=include_str!("../native-mod-manifest/samples/native-demo.nmod");
const AMBER:&str="native_demo:amber_tile\tfinish=matte";
const SLATE:&str="native_demo:slate_chunk\tgrade=rough";
const C:[Approval;2]=[Approval{canonical:AMBER,rgb:[230,141,47]},Approval{canonical:SLATE,rgb:[73,91,109]}];
const OLD:[&str;7]=["opencore:air","opencore:green_surface","opencore:brown_fill","opencore:gray_rock","opencore:pale_grit","opencore:brown_column","opencore:green_canopy"];
const COLORS:[[f32;3];7]=[[0.,0.,0.],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],[0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25]];
fn pack()->manifest::Pack{manifest::assemble(&[DEMO]).unwrap()}
fn cat()->Catalog{Catalog::new(&pack(),&C).unwrap()}
fn exact(w:&legacy::World,t:&TypedWorld,c:&Catalog){
    assert_eq!(t.cells().len(),CELLS);
    for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let id=w.get(x,y,z);let b=t.get(x,y,z).unwrap();assert_eq!(b,c.bind_legacy(id).unwrap());
        assert_eq!(t.solid(x,y,z),id!=0);assert_eq!(c.canonical(b).unwrap(),OLD[id as usize]);
        let m=c.material(b).unwrap();assert_eq!(m.solid,id!=0);assert_eq!(m.rgb,COLORS[id as usize]);
        let i=((y*DEPTH+z)*WIDTH+x)as usize;assert_eq!(t.cells()[i],b.raw());
    }}}
    for (x,y,z) in [(-1,0,0),(WIDTH,0,0),(0,-1,0),(0,HEIGHT,0),(0,0,-1),(0,0,DEPTH),(i32::MIN,i32::MAX,0)]{
        assert_eq!(t.get(x,y,z),None);assert_eq!(t.get_raw(x,y,z),None);assert!(!t.solid(x,y,z));
    }
}
fn crc(b:&mut [u8]){let end=b.len()-4;let c=slots::crc32(&b[..end]);b[end..].copy_from_slice(&c.to_le_bytes());}
#[test]fn original_seeds_and_all_edited_cells(){
    for seed in [0,1,0x12345678,u32::MAX]{
        let old=legacy::World::new(seed);let save=old.save();
        let mut world=WorldSlots::from_legacy(&save,cat()).unwrap();
        assert_eq!(world.export(0).unwrap(),save);assert_eq!(save.len(),LEGACY_BYTES);
        world.migrate(1).unwrap();exact(&old,world.typed(1).unwrap(),world.catalog());
        let mut edited=legacy::World::new(seed);for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
            edited.set(x,y,z,((x+2*y+3*z)%7)as u8);world.legacy_mut().set(x,y,z,((x+2*y+3*z)%7)as u8);
        }}}
        world.migrate(2).unwrap();exact(&edited,world.typed(2).unwrap(),world.catalog());
        assert_eq!(world.export(0).unwrap(),edited.save());
        exact(&old,world.typed(1).unwrap(),world.catalog());
        world.create(3,seed^123).unwrap();exact(&legacy::World::new(seed^123),world.typed(3).unwrap(),world.catalog());
    }
}
#[test]fn slot_limits_isolation_and_copy_only(){
    let mut w=WorldSlots::new(5,cat());let original=w.export(0).unwrap();
    assert_eq!(w.occupied(0),Ok(true));assert_eq!(w.occupied(4),Err(Error::Slot));assert_eq!(w.occupied(255),Err(Error::Slot));
    assert!(matches!(w.typed(0),Err(Error::LegacySlot)));assert!(matches!(w.typed(1),Err(Error::Missing)));
    assert_eq!(w.create(0,9),Err(Error::LegacySlot));assert_eq!(w.migrate(255),Err(Error::Slot));
    assert_eq!(w.occupied(1),Ok(false));
    w.migrate(1).unwrap();let initial=w.export(1).unwrap();let b=w.catalog().bind_line(AMBER).unwrap();
    assert_eq!(w.edit(1,16,8,16,b),Ok(true));assert_eq!(w.edit(1,16,8,16,b),Ok(false));
    assert_eq!(w.typed(1).unwrap().revision(),2);assert!(w.typed(1).unwrap().solid(16,8,16));
    assert_ne!(w.export(1).unwrap(),initial);assert_eq!(w.export(0).unwrap(),original);
    let before=w.export(1).unwrap();let bad=cat().bind_line(AMBER).unwrap();
    assert_eq!(w.edit(1,-1,0,0,bad),Err(Error::Bounds));
    assert_eq!(w.create(1,99),Err(Error::Occupied));assert_eq!(w.migrate(1),Err(Error::Occupied));
    assert_eq!(w.migrate_vxl1(1,&original),Err(Error::Occupied));
    assert_eq!(w.import(1,&before),Err(Error::Occupied));assert_eq!(w.export(1).unwrap(),before);
    assert_eq!(w.typed(1).unwrap().backing_bytes(),49152);
    w.migrate(2).unwrap();assert_eq!(w.typed(2).unwrap().get_raw(16,8,16),Some(w.catalog().bind_legacy(0).unwrap().raw()));
    let before=w.export(2).unwrap();w.legacy_mut().set(16,8,16,6);assert_eq!(w.export(2).unwrap(),before);
}
#[test]fn approved_materials_and_pack_item_canonical_rebinding(){
    let pack=pack();let c=Catalog::new(&pack,&C).unwrap();
    assert_eq!(c.material_count(),9);
    for (line,item,rgb) in [(AMBER,"native_demo:amber_tile",C[0].rgb),(SLATE,"native_demo:slate_chunk",C[1].rgb)]{
        let b=c.bind_item(&pack,pack.item_by_name(item).unwrap()).unwrap();
        assert_eq!(b,c.bind_line(line).unwrap());assert_eq!(c.canonical(b),Ok(line));
        assert_eq!(c.material(b).unwrap(),Material{rgb:rgb.map(|n|f32::from(n)/255.),solid:true});
        let legacy=pack.registry().parse_line(line).unwrap().raw();
        // This pack sorts before opencore, so raw IDs happen to coincide.
        assert_eq!(legacy,b.raw());
    }
    // Pack lexically AFTER originals shifts all its raw IDs by seven.
    let other=manifest::assemble(&[&DEMO.replace("native_demo","z_demo")]).unwrap();
    let line="z_demo:amber_tile\tfinish=matte";
    let shifted=Catalog::new(&other,&[Approval{canonical:line,rgb:[0,1,2]}]).unwrap();
    let b=shifted.bind_item(&other,other.item_by_name("z_demo:amber_tile").unwrap()).unwrap();
    assert_eq!(b.raw(),other.registry().parse_line(line).unwrap().raw()+7);assert_eq!(shifted.canonical(b),Ok(line));
    assert_eq!(c.bind_item(&other,other.item_by_name("z_demo:amber_tile").unwrap()),Err(Error::PackMismatch));
    let only=Catalog::new(&pack,&C[..1]).unwrap();
    assert_eq!(only.bind_line(SLATE),Err(Error::UnsupportedMaterial));
    assert_eq!(only.bind_item(&pack,pack.item_by_name("native_demo:slate_chunk").unwrap()),Err(Error::UnsupportedMaterial));
    for line in ["minecraft:air","minecraft:stone","minecraft:water\tlevel=0","minecraft:grass_block\tsnowy=false","native_demo:amber_tile","native_demo:amber_tile\tfinish=gloss","opencore:not_declared"]{
        assert_eq!(c.bind_line(line),Err(Error::UnsupportedMaterial));
        assert!(matches!(Catalog::new(&pack,&[Approval{canonical:line,rgb:[0;3]}]),Err(Error::UnsupportedMaterial)));
    }
    assert!(matches!(Catalog::new(&pack,&[C[0],C[0]]),Err(Error::Duplicate)));
    let plain=manifest::assemble(&["NMOD1\tnative_demo\t1.0.0\nitem\tnative_demo:powder\t64\tplain\n"]).unwrap();
    let pc=Catalog::new(&plain,&[]).unwrap();
    assert_eq!(pc.bind_item(&plain,plain.item_by_name("native_demo:powder").unwrap()),Err(Error::NotBlockItem));
}
#[test]fn catalog_identity_all_codes_and_same_numeric_mismatch(){
    let p=pack();let c=Catalog::new(&p,&C).unwrap();
    let reverse=Catalog::new(&p,&[C[1],C[0]]).unwrap();
    assert_eq!(c.policy_fingerprint(),reverse.policy_fingerprint());assert_eq!(c.registry_fingerprint(),reverse.registry_fingerprint());
    let variant=Catalog::new(&p,&[Approval{canonical:AMBER,rgb:[1,2,3]},C[1]]).unwrap();
    assert_eq!(c.registry_fingerprint(),variant.registry_fingerprint());assert_ne!(c.policy_fingerprint(),variant.policy_fingerprint());
    let f=c.policy_fingerprint();
    for raw in u16::MIN..=u16::MAX{
        let got=c.bind_raw(raw,f);
        assert_eq!(got.is_ok(),(256..265).contains(&raw));if let Ok(b)=got{assert_eq!(b.raw(),raw);}
        assert_eq!(c.bind_raw(raw,[0;32]),Err(Error::PolicyMismatch));
    }
    let old=variant.bind_line(AMBER).unwrap();assert_eq!(old.raw(),c.bind_line(AMBER).unwrap().raw());
    let mut w=WorldSlots::new(11,c);w.create(1,11).unwrap();let before=w.export(1).unwrap();
    assert_eq!(w.edit(1,0,0,0,old),Err(Error::PolicyMismatch));assert_eq!(w.export(1).unwrap(),before);
    assert_eq!(w.typed(1).unwrap().revision(),1);
    let different=manifest::assemble(&[&DEMO.replace("1.0.0","1.0.1")]).unwrap();
    let dc=Catalog::new(&different,&C).unwrap();assert_eq!(dc.registry_fingerprint(),w.catalog().registry_fingerprint());
    assert_ne!(dc.policy_fingerprint(),w.catalog().policy_fingerprint());
    assert_eq!(w.edit(1,0,0,0,dc.bind_line(AMBER).unwrap()),Err(Error::PolicyMismatch));
}
#[test]fn typed_snapshot_exact_and_corruption_transactional(){
    let mut w=WorldSlots::new(99,cat());w.create(1,101).unwrap();
    let a=w.catalog().bind_line(AMBER).unwrap();let s=w.catalog().bind_line(SLATE).unwrap();
    w.edit(1,0,0,0,a).unwrap();w.edit(1,31,23,31,s).unwrap();
    let original=w.export(1).unwrap();assert_eq!(original.len(),TYPED_BYTES);
    assert_eq!(&original[..12],b"VXS2\x01\x01\x20\x18\x20\x02\x00\x00");assert_eq!(&original[12..16],&101u32.to_le_bytes());
    let mut target=WorldSlots::new(9,cat());let legacy=target.export(0).unwrap();
    // Check both un-repaired CRC and header/identity fields with repaired CRC.
    for (off,e) in [(0,Error::Header),(4,Error::Header),(5,Error::Header),(6,Error::Header),(9,Error::Header),(10,Error::Header),(16,Error::PackMismatch),(48,Error::RegistryMismatch),(80,Error::PolicyMismatch)]{
        let mut b=original.clone();b[off]^=1;crc(&mut b);assert_eq!(target.import(1,&b),Err(e));assert_eq!(target.occupied(1),Ok(false));
    }
    let mut b=original.clone();b[HEADER]^=1;assert_eq!(target.import(1,&b),Err(Error::Checksum));
    for raw in [0u16,1,114,115,255,265,65535]{
        let mut b=original.clone();b[HEADER..HEADER+2].copy_from_slice(&raw.to_le_bytes());crc(&mut b);
        assert_eq!(target.import(1,&b),Err(Error::UnknownCode));assert_eq!(target.occupied(1),Ok(false));
    }
    let mut b=original.clone();b.push(0);assert_eq!(target.import(1,&b),Err(Error::Length));
    assert_eq!(target.import(1,&original[..original.len()-1]),Err(Error::Length));
    assert_eq!(target.import(2,&original),Err(Error::Header));assert_eq!(target.import(0,&original),Err(Error::LegacySlot));
    target.import(1,&original).unwrap();assert_eq!(target.export(1).unwrap(),original);
    assert_eq!(target.export(0).unwrap(),legacy);assert_eq!(target.typed(1).unwrap().revision(),1);
    assert_eq!(target.typed(1).unwrap().cells(),w.typed(1).unwrap().cells());
    assert_eq!(target.import(1,&[]),Err(Error::Occupied));
    assert_eq!(target.export(1).unwrap(),original);
    let c=Catalog::new(&pack(),&[Approval{canonical:AMBER,rgb:[1,2,3]},C[1]]).unwrap();
    let mut changed=WorldSlots::new(0,c);assert_eq!(changed.import(1,&original),Err(Error::PolicyMismatch));
    assert_eq!(changed.occupied(1),Ok(false));
}
#[test]fn external_legacy_validation_and_exact_rollback(){
    let mut world=WorldSlots::new(45,cat());let default=world.export(0).unwrap();
    let mut old=legacy::World::new(5);old.set(0,0,0,6);let original=old.save();
    for off in [0usize,4,5,6,7]{
        let mut b=original.clone();b[off]^=1;crc(&mut b);
        assert_eq!(world.migrate_vxl1(1,&b),Err(Error::Legacy("header")));
    }
    let mut b=original.clone();b[12]=0xf7;crc(&mut b);assert_eq!(world.migrate_vxl1(1,&b),Err(Error::Legacy("block")));
    let mut b=original.clone();b[12]^=7;assert_eq!(world.migrate_vxl1(1,&b),Err(Error::Legacy("checksum")));
    assert_eq!(world.migrate_vxl1(1,&original[..original.len()-1]),Err(Error::Legacy("length")));
    assert_eq!(world.occupied(1),Ok(false));assert_eq!(world.export(0).unwrap(),default);
    world.migrate_vxl1(1,&original).unwrap();exact(&old,world.typed(1).unwrap(),world.catalog());
    assert_eq!(world.typed(1).unwrap().seed(),5);assert_eq!(world.export(0).unwrap(),default);
}
