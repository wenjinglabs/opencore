// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code)]#[path="registry.rs"]mod registry;
use registry::*;
fn hex(b:[u8;32])->String{b.iter().map(|x|format!("{x:02x}")).collect()}
fn repair(b:&mut [u8]){let end=b.len()-4;let crc=crc32(&b[..end]);b[end..].copy_from_slice(&crc.to_le_bytes());}
#[test]fn exhaustive_builtins_and_legacy_meanings(){
    let reg=Registry::builtin_only();assert_eq!(reg.len(),115);
    let mut unique=std::collections::BTreeSet::new();
    for raw in 0..BUILTIN_COUNT{
        let id=reg.from_raw(raw).unwrap();let builtin=decode_builtin(raw).unwrap();
        assert_eq!(builtin.id(),id);let canonical=builtin.canonical();
        assert!(unique.insert(canonical.clone()));assert_eq!(reg.canonical(id),Some(canonical.as_str()));
        assert_eq!(reg.parse_line(&canonical),Ok(id));
        if raw<72{assert_eq!(canonical,v1::StateId::from_byte(raw as u8).unwrap().state().canonical());}
    }
    for x in BUILTIN_COUNT..=u16::MAX{assert!(reg.from_raw(x).is_none())}
    assert_eq!(WaterLevel::new(8),None);assert_eq!(Power::new(16),None);
}
#[test]fn exact_properties_and_scope(){
    let r=Registry::builtin_only();
    assert_eq!(r.parse_line("minecraft:redstone_wire\twest=side\tsouth=none\tpower=9\tnorth=none\teast=side").unwrap().raw(),89);
    assert_eq!(r.parse_line("minecraft:redstone_wire\tnorth=side\teast=none\tsouth=side\twest=none\tpower=15").unwrap().raw(),111);
    for line in [
        "minecraft:water","minecraft:water\tlevel=8","minecraft:water\tlevel=15","minecraft:water\tlevel=00","minecraft:water\tlevel=-1","minecraft:water\tlevel=0\tlevel=0",
        "minecraft:water\tlevel=0\tsome=1",
        "minecraft:redstone_wire\teast=side\tnorth=side\tpower=7\tsouth=none\twest=none",
        "minecraft:redstone_wire\teast=up\tnorth=none\tpower=7\tsouth=none\twest=side",
        "minecraft:redstone_wire\teast=side\tnorth=none\tpower=16\tsouth=none\twest=side",
        "minecraft:redstone_wire\teast=side\tnorth=none\tpower=01\tsouth=none\twest=side",
        "minecraft:redstone_wire\teast=none\tnorth=none\tpower=0\tsouth=none\twest=none",
        "minecraft:redstone_wire\teast=side\tnorth=none\tpower=0\twest=side",
        "minecraft:redstone_lamp\tlit=True","minecraft:redstone_lamp","minecraft:redstone_block\tfoo=bar",
        "minecraft:stone\tfoo=bar","minecraft:repeater","unregistered:thing\tx=a",
    ]{assert!(r.parse_line(line).is_err(),"accepted {line}");}
}
#[test]fn deterministic_explicit_extensions_and_fingerprint(){
    let a=["my_mod:machine\tpower=on\taxis=x","my_mod:machine\taxis=x\tpower=off","another:frame"];
    let b=[a[2],a[1],"my_mod:machine\taxis=x\tpower=on"];
    let r=Registry::new(&a).unwrap();let reorder=Registry::new(&b).unwrap();
    assert_eq!(r.fingerprint(),reorder.fingerprint());assert_ne!(r.fingerprint(),Registry::builtin_only().fingerprint());
    assert_eq!(r.parse_line("another:frame").unwrap().raw(),256);
    let on=r.parse_line(a[0]).unwrap();assert_eq!(on.raw(),258);assert_eq!(r.canonical(on),Some("my_mod:machine\taxis=x\tpower=on"));
    assert!(r.parse_line("my_mod:machine\taxis=y\tpower=on").is_err());
    assert!(matches!(Registry::new(&[a[0],b[2]]),Err(Error::Duplicate)));
    assert!(matches!(Registry::new(&["minecraft:stone"]),Err(Error::ExtensionNamespace)));
    assert!(matches!(Registry::new(&["minecraft:unknown"]),Err(Error::ExtensionNamespace)));
    assert!(matches!(Registry::new(&["x:a\tk=bad value"]),Err(Error::PropertyValue)));
    assert!(matches!(Registry::new(&["x:a\tk=1\tk=2"]),Err(Error::PropertyKeys)));
    assert!(matches!(Registry::new(&vec!["x:a";MAX_EXTENSIONS+1]),Err(Error::ManifestLimit)));
    let different=Registry::new(&["different:block"]).unwrap();assert_ne!(r.fingerprint(),different.fingerprint());
    for i in 115..256{assert!(r.from_raw(i).is_none())}
}
#[test]fn exact_legacy_conversion_and_v2_snapshot(){
    let v1cells=(0..CELLS).map(|i|v1::StateId::from_byte((i%72)as u8).unwrap()).collect();
    let old=v1::StateSection::new([-16,-64,16],v1cells).unwrap().save();
    assert_eq!(old.len(),4120);
    let r=Registry::builtin_only();let mut s=Section::from_v1(&old,&r).unwrap();
    for y in 0..16{for z in 0..16{for x in 0..16{let i=x+16*z+256*y;assert_eq!(s.get(x,y,z).unwrap().raw(),(i%72)as u16);}}}
    assert_eq!(s.to_v1(&r).unwrap(),old);
    let bytes=s.save(&r).unwrap();assert_eq!(bytes.len(),8248);
    assert_eq!(Section::load(&bytes,&r).unwrap(),s);
    assert!(s.set_line(&r,0,"minecraft:water\tlevel=7").unwrap());
    assert_eq!(s.canonical_at(&r,0),Ok("minecraft:water\tlevel=7"));
    assert_eq!(s.to_v1(&r),Err(Error::Downgrade));
    assert!(!s.set_line(&r,0,"minecraft:water\tlevel=7").unwrap());
    assert_eq!(s.get(16,0,0),None);
    let now=s.save(&r).unwrap();assert_eq!(Section::load(&now,&r).unwrap(),s);
    for line in ["minecraft:water\tlevel=8","minecraft:water","unknown:x"]{
        assert!(s.set_line(&r,0,line).is_err());assert_eq!(s.save(&r).unwrap(),now);
    }
    assert_eq!(s.set_line(&r,CELLS,"minecraft:air"),Err(Error::Range));
    s.replace_from_bytes(&bytes,&r).unwrap();assert_eq!(s.to_v1(&r).unwrap(),old);
}
#[test]fn malformed_codec_and_registry_rollback(){
    let a=Registry::new(&["a:block\tx=1"]).unwrap();let b=Registry::new(&["b:other\tx=1"]).unwrap();
    let mut s=Section::from_lines([0,96,-16],&a,&vec!["a:block\tx=1";CELLS]).unwrap();
    let good=s.save(&a).unwrap();
    assert_eq!(s.save(&b),Err(Error::RegistryMismatch));
    assert_eq!(s.canonical_at(&b,0),Err(Error::RegistryMismatch));
    assert_eq!(s.set_line(&b,0,"b:other\tx=1"),Err(Error::RegistryMismatch));
    assert_eq!(Section::load(&good,&b),Err(Error::RegistryMismatch));
    assert_eq!(s.replace_from_bytes(&good,&b),Err(Error::RegistryMismatch));
    for n in [0,7,39,51,8247]{assert!(Section::load(&good[..n],&a).is_err())}
    let mut trailing=good.clone();trailing.push(0);assert_eq!(Section::load(&trailing,&a),Err(Error::Length));
    for i in [0,4,5,6,7,8,39,40,52,good.len()-1]{
        let mut bad=good.clone();bad[i]^=1;assert!(s.replace_from_bytes(&bad,&a).is_err());assert_eq!(s.save(&a).unwrap(),good);
    }
    let mut bad=good.clone();bad[52..54].copy_from_slice(&115u16.to_le_bytes());repair(&mut bad);
    assert_eq!(Section::load(&bad,&a),Err(Error::UnknownCode));
    let mut bad=good.clone();bad[52..54].copy_from_slice(&257u16.to_le_bytes());repair(&mut bad);
    assert_eq!(Section::load(&bad,&a),Err(Error::UnknownCode));
    let mut bad=good.clone();bad[40..44].copy_from_slice(&(-17i32).to_le_bytes());repair(&mut bad);
    assert_eq!(Section::load(&bad,&a),Err(Error::Origin));
    assert_eq!(s.save(&a).unwrap(),good);
}
#[test]fn local_palette_limits_and_exact_decode(){
    let declarations:Vec<_>=(0..257).map(|i|format!("mod:x\tvariant={i}")).collect();
    let refs:Vec<_>=declarations.iter().map(String::as_str).collect();
    let r=Registry::new(&refs).unwrap();
    for n in [1,3,115,256,257]{
        let lines:Vec<_>=(0..CELLS).map(|i|refs[i%n]).collect();
        let section=Section::from_lines([0;3],&r,&lines).unwrap();
        let p=LocalPalette::from_section(&section);
        if n==257{assert!(matches!(p,Err(Error::PaletteLimit)));continue}
        let p=p.unwrap();
        for(i,x)in section.cells().iter().enumerate(){assert_eq!(p.get(i),Some(*x));}
        assert_eq!(p.get(CELLS),None);
        let mut out=[r.from_raw(0).unwrap();CELLS];p.copy_to(&mut out);assert_eq!(&out[..],section.cells());
        assert_eq!(p.decode(&r).unwrap(),section);
        assert!(matches!(p.decode(&Registry::builtin_only()),Err(Error::RegistryMismatch)));
    }
}
#[test]fn stable_fingerprint_serialization_independent_stream(){
    let r=Registry::new(&["m:x\tq=1","m:x\tq=2"]).unwrap();
    // Preserve an explicit standard fingerprint fixture after independent
    // external Python comparison; no private game data is involved.
    assert_eq!(hex(Registry::builtin_only().fingerprint()),"e9922a8e06931b7e276fd3fe055e050b01e07068735365e539900f1a97205cf6");
    assert_eq!(hex(r.fingerprint()),"c7c87635594e3d8515d4d47125f997f580f98656a1ccf7b81dfe44e86889bdcd");
    assert_eq!(r.fingerprint(),Registry::new(&["m:x\tq=2","m:x\tq=1"]).unwrap().fingerprint());
}
