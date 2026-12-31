// Differential release check for resident and saved palette behavior on generated inputs.
use base::paletted::{PalettedContainer as B, Strategy as BS};
use trial::paletted::{PalettedContainer as T, Strategy as TS};

fn matched(b:&B,t:&T,n:usize){
    assert_eq!(b.bits(),t.bits());assert_eq!(b.palette(),t.palette());assert_eq!(b.is_global(),t.is_global());
    assert_eq!(b.palette_values(),t.palette_values());assert_eq!(b.uniform(),t.uniform());assert_eq!(b.palette_len(),t.palette_len());
    assert_eq!(b.to_wire(),t.to_wire()); let mut vb=vec![1;n];let mut vt=vec![2;n];
    b.unpack(&mut vb);t.unpack(&mut vt);assert_eq!(vb,vt);
    for i in 0..n {assert_eq!(b.get(i),vb[i]);assert_eq!(t.get(i),vb[i]);}
    let bp=b.pack();let tp=t.pack();assert_eq!(bp.bits,tp.bits);assert_eq!(bp.palette,tp.palette);assert_eq!(bp.data,tp.data);
    let (x,p,w)=b.to_wire(); let br=B::from_wire(b.strategy(),x,p.clone(),w.to_vec()); let tr=T::from_wire(t.strategy(),x,p,w.to_vec());
    // Narrow global widths can be decoded as a local palette by the pinned wire format.
    match (br,tr){(Ok(b),Ok(t))=>assert_eq!(b.to_wire(),t.to_wire()),(Err(a),Err(b))=>assert_eq!(format!("{a:?}"),format!("{b:?}")),_=>panic!("wire acceptance mismatch")}
    let br=B::from_packed(b.strategy(),bp.palette,bp.data.as_deref()).unwrap();
    let tr=T::from_packed(t.strategy(),tp.palette,tp.data.as_deref()).unwrap();assert_eq!(br.to_wire(),tr.to_wire());
    let mut seen=std::collections::HashSet::new();
    let ordered:Vec<_>=vb.iter().cloned().filter(|v|seen.insert(*v)).collect();
    assert_eq!(ordered,b.pack().palette);
}
fn val(x:usize,mode:u32)->u32 {
    let x=x as u32;match mode{0=>x,1=>65000+x,2=>0xffff_ffffu32-x,3=>x.wrapping_mul(131071),4=>(x*199+73)%65536,5=>65520+x,6=>255+x,_=>unreachable!()}
}
fn main(){
 let mut count=0;let mut malformed=0;
 for bio in [false,true]{
   let n:usize=if bio{64}else{4096};let cap=if bio{8}else{256};
   for bits in 1u8..=32{
     let (s,q)=if bio {(BS::biomes(bits),TS::biomes(bits))}else{(BS::blocks(bits),TS::blocks(bits))};
     for k in [cap-1,cap,cap+1,n]{
       for place in 0..3 {
        for mode in 0..7 {
         let v:Vec<_>=(0..n).map(|i|{let x=match place {0=>i%k,1=>(i+k).saturating_sub(n).min(k-1),_=>if i==n-1{k-1}else{(i*31+11)%(k-1)}}; val(x,mode)}).collect();
         let mut bc=B::from_values(s,&v);let mut tc=T::from_values(q,&v);matched(&bc,&tc,n);
         if !bc.is_global() || bits==32 || (v.iter().max().copied().unwrap() as u64)<(1u64<<bits){
           for i in 0..n{assert_eq!(bc.get(i),v[i]);assert_eq!(tc.get(i),v[i]);}
         }
         for (j,index) in [0,1,n/2,n-1,n-1].into_iter().enumerate(){
          let value=if j==4{tc.get(index)}else{val(j+99,mode)};assert_eq!(bc.set(index,value),tc.set(index,value));
         }
         matched(&bc,&tc,n);count+=1;
        }
       }
     }
   }
   let (bs,ts)=if bio{(BS::biomes(32),TS::biomes(32))}else{(BS::blocks(32),TS::blocks(32))};
   // A saved palette need not be minimal or unique; invalid indexes at either end
   // must have identical error details and cannot be skipped by an early global switch.
   let plen=cap+1; let bp=base::paletted::ceil_log2(plen);let per=64usize/usize::from(bp);let wl=n.div_ceil(per);
   for kind in 0..3 {
      let p:Vec<u32>=(0..plen).map(|i|if kind==2{0}else if kind==1{(i%2) as u32}else{val(i,4)}).collect();
      for at in [0,n-1] { for id in [0,1,cap,plen,(1usize<<bp)-1] {
        let mut w=vec![0;wl];w[at/per] |= (id as u64)<<((at%per)*usize::from(bp));
        match (B::from_packed(bs,p.clone(),Some(&w)),T::from_packed(ts,p.clone(),Some(&w))){
          (Ok(b),Ok(t))=>matched(&b,&t,n),
          (Err(e),Err(f))=>assert_eq!(format!("{e:?}"),format!("{f:?}")),_=>panic!("packed disagreement")
        } count+=1;
      }}
   }
   // Force eight occupied probes both during seeding and after building a valid sparse prefix.
   let collide:Vec<_>=(0u32..).filter(|x| x.wrapping_mul(0x9e3779b9)>>24==0).take(140).collect();
   for k in [17usize,31,127,128,129] {for late in [false,true] {
      let v:Vec<_>=(0..n).map(|i| if late && i<n/2{(i%31) as u32 * 257}else{collide[i%k]}).collect();
      matched(&B::from_values(bs,&v),&T::from_values(ts,&v),n); count+=1;
   }}
   // Public construction rejects a non-global shape mismatch even for a uniform section.
   // API asserts bad lengths, keeping wrong shapes from exposing the scratch builder.
   std::panic::set_hook(Box::new(|_|{}));
   for len in [0,1,n-1,n+1]{
      let v=vec![0;len];let bs=if bio{BS::biomes(8)}else{BS::blocks(16)};let ts=if bio{TS::biomes(8)}else{TS::blocks(16)};
      assert!(std::panic::catch_unwind(|| B::from_values(bs,&v)).is_err());
      assert!(std::panic::catch_unwind(|| T::from_values(ts,&v)).is_err());malformed+=1;
   }
   drop(std::panic::take_hook());
 }
 println!("matched {count} generated constructor/edit cases, {malformed} wrong-length pairs; exact resident, wire (including rejection), saved fields and cells");
}
