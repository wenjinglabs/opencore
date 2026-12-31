// SPDX-License-Identifier: Apache-2.0
#[path="world.rs"] mod world;
use world::*;
use std::collections::BTreeMap;
fn id(x:u8)->StateId{StateId::from_byte(x).unwrap()}
fn crc32(bytes:&[u8])->u32{let mut s=!0u32;for &b in bytes{s^=b as u32;for _ in 0..8{s=(s>>1)^(0xedb88320&0u32.wrapping_sub(s&1));}}!s}
fn repair(b:&mut [u8]){let end=b.len()-4;let crc=crc32(&b[..end]);b[end..].copy_from_slice(&crc.to_le_bytes());}
#[test]fn signed_coordinates_and_bounds(){
    for (x,o,l) in [(-30_000_000,-30_000_000,0),(-17,-32,15),(-16,-16,0),(-1,-16,15),(0,0,0),(15,0,15),(16,16,0),(30_000_015,30_000_000,15)]{
        assert_eq!(locate([x,x,x]),Ok(([o,o,o],l*273)));
    }
    for x in [i32::MIN,i32::MAX,-30_000_001,30_000_016]{
        assert_eq!(locate([x,0,0]),Err(Error::Coordinate));assert_eq!(locate([0,x,0]),Err(Error::Coordinate));
    }
    assert_eq!(locate([-1,17,-16]),Ok(([-16,16,-16],15+256)));
    let mut w=SparseWorld::new(2).unwrap();
    assert_eq!(w.insert_uniform([1,0,0],id(0)),Err(Error::Origin));
    assert_eq!(w.get([0,0,0]),Ok(None));
    assert_eq!(w.set([0,0,0],id(0)),Err(Error::Missing));
    w.insert_uniform([-16,-16,-16],id(0)).unwrap();
    w.insert_uniform([0,0,0],id(1)).unwrap();
    assert_eq!(w.get([-1,-1,-1]),Ok(Some(id(0))));
    assert_eq!(w.get([0,0,0]),Ok(Some(id(1))));
    assert_eq!(w.get([-16,0,0]),Ok(None));
}
#[test]fn budgets_and_revision_noops(){
    assert!(matches!(SparseWorld::new(MAX_SECTIONS+1),Err(Error::SectionBudget)));
    assert!(matches!(SparseWorld::with_limits(2,3),Err(Error::DenseBudget)));
    let mut nil=SparseWorld::new(0).unwrap();
    assert_eq!(nil.insert_uniform([0;3],id(0)),Err(Error::SectionBudget));
    let mut w=SparseWorld::with_limits(2,1).unwrap();
    w.insert_uniform([-16,0,0],id(3)).unwrap();w.insert_uniform([0,0,0],id(2)).unwrap();
    assert_eq!(w.memory().payload_bytes,0);
    let initial=w.revision();
    assert_eq!(w.insert_uniform([0;3],id(0)),Err(Error::Duplicate));
    assert_eq!(w.insert_uniform([16,0,0],id(0)),Err(Error::SectionBudget));
    assert_eq!(w.set([-1,1,1],id(3)),Ok(false));assert_eq!(w.revision(),initial);
    assert_eq!(w.set([-1,1,1],id(71)),Ok(true));let changed=w.revision();
    assert_eq!(w.memory().dense_sections,1);assert_eq!(w.memory().payload_bytes,4096);
    assert_eq!(w.set([1,1,1],id(4)),Err(Error::DenseBudget));
    assert_eq!(w.get([1,1,1]),Ok(Some(id(2))));assert_eq!(w.revision(),changed);
    assert_eq!(w.set([1,1,1],id(2)),Ok(false));assert_eq!(w.revision(),changed);
    assert_eq!(w.compact_uniform([-16,0,0]),Ok(false));
    w.set([-1,1,1],id(3)).unwrap();let rev=w.revision();
    assert_eq!(w.compact_uniform([-16,0,0]),Ok(true));
    assert_eq!(w.revision(),rev);assert_eq!(w.memory().payload_bytes,0);
    assert_eq!(w.memory().peak_payload_bytes,4096);
    assert_eq!(w.set([1,1,1],id(4)),Ok(true));
    assert_eq!(w.get([-1,1,1]),Ok(Some(id(3))));assert_eq!(w.get([1,1,1]),Ok(Some(id(4))));
}
#[test]fn exact_sidecar_import_export(){
    let a=StateSection::new([-16,96,16],(0..SECTION_CELLS).map(|i|id((i%STATE_COUNT as usize)as u8)).collect()).unwrap().save();
    let b=StateSection::new([0,-64,0],vec![id(12);SECTION_CELLS]).unwrap().save();
    assert_eq!(a.len(),SECTION_BYTES);
    let mut w=SparseWorld::with_limits(2,1).unwrap();
    w.import_mcsr(&a).unwrap();w.import_mcsr(&b).unwrap();
    assert_eq!(w.export_mcsr([-16,96,16]).unwrap(),a);assert_eq!(w.export_mcsr([0,-64,0]).unwrap(),b);
    for y in 0..16{for z in 0..16{for x in 0..16{
        assert_eq!(w.get([-16+x,96+y,16+z]),Ok(Some(id(((x+16*z+256*y)%STATE_COUNT as i32)as u8))));
    }}}
    assert_eq!(w.memory().dense_sections,1);
    let before=w.save().unwrap();let rev=w.revision();
    assert_eq!(w.import_mcsr(&a),Err(Error::Duplicate));
    assert_eq!(w.export_mcsr([0,0,0]),Err(Error::Missing));
    let mut bad=a.clone();bad[20]=255;repair(&mut bad);
    assert_eq!(w.import_mcsr(&bad),Err(Error::Mcsr("unknown_state_id")));
    let mut bad=a.clone();bad[20]^=1;assert_eq!(w.import_mcsr(&bad),Err(Error::Mcsr("checksum")));
    assert_eq!(w.save().unwrap(),before);assert_eq!(w.revision(),rev);
    let mut tiny=SparseWorld::with_limits(1,0).unwrap();assert_eq!(tiny.import_mcsr(&a),Err(Error::DenseBudget));
    assert_eq!(tiny.memory().sections,0);tiny.import_mcsr(&b).unwrap();
}
#[test]fn deterministic_canonical_snapshot_and_budget_load(){
    let mut a=SparseWorld::new(3).unwrap();let mut b=SparseWorld::new(3).unwrap();
    for (w,origins) in [(&mut a,[[0,0,0],[-16,0,0],[16,0,0]]),(&mut b,[[16,0,0],[0,0,0],[-16,0,0]])]{
        for o in origins{w.insert_uniform(o,id(3)).unwrap();}
        w.set([-1,1,1],id(4)).unwrap();
    }
    a.set([1,1,1],id(6)).unwrap();a.set([1,1,1],id(3)).unwrap();
    assert_eq!(a.memory().dense_sections,2);assert_eq!(b.memory().dense_sections,1);
    let bytes=a.save().unwrap();assert_eq!(bytes,b.save().unwrap());
    let c=SparseWorld::load(&bytes,3,1).unwrap();
    assert_eq!(c.memory().dense_sections,1);assert_eq!(c.revision(),1);assert_eq!(c.save().unwrap(),bytes);
    for o in [[0,0,0],[-16,0,0],[16,0,0]]{assert_eq!(a.export_mcsr(o).unwrap(),c.export_mcsr(o).unwrap());}
    assert!(matches!(SparseWorld::load(&bytes,2,2),Err(Error::SectionBudget)));
    assert!(matches!(SparseWorld::load(&bytes,3,0),Err(Error::DenseBudget)));
    let empty=SparseWorld::new(0).unwrap().save().unwrap();
    assert_eq!(empty.len(),16);assert_eq!(SparseWorld::load(&empty,0,0).unwrap().save().unwrap(),empty);
}
#[test]fn malformed_snapshot_rejection(){
    let mut w=SparseWorld::new(2).unwrap();w.insert_uniform([-16,0,0],id(1)).unwrap();w.insert_uniform([0,0,0],id(2)).unwrap();
    let bytes=w.save().unwrap();
    for n in 0..bytes.len(){assert!(SparseWorld::load(&bytes[..n],2,2).is_err())}
    let mut bad=bytes.clone();bad.push(0);assert!(SparseWorld::load(&bad,2,2).is_err());
    for i in [0,4,6,8,12,25,26,39,bytes.len()-1]{let mut bad=bytes.clone();bad[i]^=1;assert!(SparseWorld::load(&bad,2,2).is_err());}
    let mut duplicate=bytes.clone();let o=duplicate[12..24].to_vec();duplicate[26..38].copy_from_slice(&o);repair(&mut duplicate);
    assert!(matches!(SparseWorld::load(&duplicate,2,2),Err(Error::Order)));
    let mut bad=bytes.clone();bad[25]=72;repair(&mut bad);assert!(matches!(SparseWorld::load(&bad,2,2),Err(Error::State)));
    let mut bad=bytes.clone();bad[24]=2;repair(&mut bad);assert!(matches!(SparseWorld::load(&bad,2,2),Err(Error::Tag)));
    // Noncanonical uniform-as-dense record, correctly checksummed.
    let mut dense=bytes[..25].to_vec();dense[8..12].copy_from_slice(&1u32.to_le_bytes());dense[24]=1;
    dense.extend_from_slice(&[3;SECTION_CELLS]);dense.extend_from_slice(&[0;4]);repair(&mut dense);
    assert!(matches!(SparseWorld::load(&dense,2,2),Err(Error::NonCanonical)));
}
fn rng(r:&mut u64)->u64{*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;*r}
#[test]fn exact_multisection_random_oracle_and_reload(){
    let mut w=SparseWorld::new(32).unwrap();let mut map=BTreeMap::new();
    for x in -2i32..2{for y in -1..1{for z in -2..2{
        let o=[x*16,y*16,z*16];let state=id(((x+y+z).rem_euclid(72))as u8);
        map.insert(o,[state;SECTION_CELLS]);w.insert_uniform(o,state).unwrap();
    }}}
    let mut r=0xfeab1234_u64;
    for i in 0..100_000{
        let pos=[(rng(&mut r)%70)as i32-35,(rng(&mut r)%38)as i32-19,(rng(&mut r)%70)as i32-35];
        let [x,y,z]=pos;let origin=[x.div_euclid(16)*16,y.div_euclid(16)*16,z.div_euclid(16)*16];
        let index=(x-origin[0]+16*(z-origin[2])+256*(y-origin[1]))as usize;
        let expected=map.get(&origin).map(|v|v[index]);assert_eq!(w.get(pos),Ok(expected));
        let value=id((rng(&mut r)%72)as u8);
        if let Some(cells)=map.get_mut(&origin){assert_eq!(w.set(pos,value),Ok(cells[index]!=value));cells[index]=value;}
        else{assert_eq!(w.set(pos,value),Err(Error::Missing));}
        if i%5000==4999{
            for (&origin,cells) in &map{
                let side=StateSection::load(&w.export_mcsr(origin).unwrap()).unwrap();
                assert_eq!(side.cells(),cells);
            }
            let bytes=w.save().unwrap();w=SparseWorld::load(&bytes,32,32).unwrap();
            assert_eq!(w.save().unwrap(),bytes);
        }
    }
}
#[test]fn hard_section_limit(){
    let mut w=SparseWorld::with_limits(MAX_SECTIONS,0).unwrap();
    for i in 0..MAX_SECTIONS{w.insert_uniform([i as i32*16,0,-16],id((i%72)as u8)).unwrap();}
    let before=w.memory();assert_eq!(before.sections,MAX_SECTIONS);assert_eq!(before.payload_bytes,0);
    assert_eq!(w.insert_uniform([-16,0,0],id(0)),Err(Error::SectionBudget));assert_eq!(w.memory(),before);
    for i in 0..MAX_SECTIONS{assert_eq!(w.get([i as i32*16+15,15,-1]),Ok(Some(id((i%72)as u8))));}
    let bytes=w.save().unwrap();assert_eq!(bytes.len(),16+14*MAX_SECTIONS);
    assert_eq!(SparseWorld::load(&bytes,MAX_SECTIONS,0).unwrap().save().unwrap(),bytes);
}
