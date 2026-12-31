#[test] fn independent_seeded_finite_inventory_pair_history(){
 let r=reg();let p=pack();let amber=item(&p,AMBER);let slate=item(&p,SLATE);
 let mut rng=0x12345678u64;
 let mut ops=0;let mut crafts=0;let mut placements=0;let mut removes=0;let mut refusals=0;let mut reopened=0;
 for cycle in 0..16 {
  let mut mslate=6+(cycle%7) as u16;let mut mamber=(cycle%3)as u16;
  let mut s=new(&p,&r,128,initial(&p,mslate as u8,mamber as u8,8));
  let mut generation_model=1u64;let mut rev=1u64;
  for j in 0..72 {
   rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1);
   if j%7==0{let _=s.teleport_current(s.horizon(),if (rng>>17)&1==0{FEET}else{UP});}
   aim_left(&mut s);
   let h=s.horizon();let wire=snap(&s);let stock=s.inventory().clone();let pose=s.game().pose().map(f32::to_bits);
   let mut changed=false;
   match (rng>>32)%5 {
    0=>{let got=s.craft_named(h,RECIPE);if mslate>=2{let x=got.unwrap();assert_eq!((x.result.output,x.result.count,x.result.consumed),(amber,1,2));mslate-=2;mamber+=1;generation_model+=1;crafts+=1;changed=true;}else{assert_eq!(got,Err(Error::Inventory(crafting::Error::Insufficient)));}}
    1|2=>{let got=s.place_ray(h,amber);if mamber==0{assert_eq!(got,Err(Error::Inventory(crafting::Error::Insufficient)));}else if let Ok(Some(x))=got{mamber-=1;generation_model+=1;rev+=1;placements+=1;changed=true;assert_eq!(x.remaining,mamber);assert_eq!((x.edit.before,x.edit.after),(0,7));assert_eq!(raw_at(&s,x.edit),r.parse_line(crate::adapter::ORIGINAL[7]).unwrap().raw());}}
    3=>{if let Ok(Some(x))=s.remove_ray_no_drop(h){generation_model+=1;rev+=1;removes+=1;changed=true;assert_eq!(x.edit.after,0);assert_eq!(raw_at(&s,x.edit),r.parse_line(crate::adapter::ORIGINAL[0]).unwrap().raw());}assert_eq!(s.inventory(),&stock);}
    _=>{let stale=Horizon{owner:h.owner^0x8000000000000000,..h};assert_eq!(s.place_ray(stale,amber),Err(Error::Stale));assert_eq!(s.remove_ray_no_drop(stale),Err(Error::Stale));}
   }
   if !changed {refusals+=1;assert_eq!(snap(&s),wire);assert_eq!(s.inventory(),&stock);assert_eq!(s.horizon(),h);}
   assert_eq!(s.game().pose().map(f32::to_bits),pose);
   assert_eq!(s.horizon().generation,generation_model);assert_eq!(s.horizon().delta_revision,rev);
   assert_eq!(s.inventory().total(&p,slate),Ok(mslate));assert_eq!(s.inventory().total(&p,amber),Ok(mamber));
   assert_eq!(s.info().dirty,generation_model!=s.info().opened_generation);
   let b=snap(&s);let(w,ir,i)=spans(&b);
   assert_eq!(le64(&b[8..16]),generation_model);assert_eq!(le64(&b[pair::HEADER+8..w]),generation_model);assert_eq!(le64(&b[ir+8..i]),generation_model);
   assert_eq!(le32(&b[b.len()-4..]),crc(&b[..b.len()-4]));
   let mut am=0u16;let mut sl=0u16;
   for q in b[i+40..b.len()-8].chunks_exact(4){let id=u16::from_le_bytes([q[0],q[1]]);let count=u16::from(q[2]);assert_eq!(q[3],0);if id==amber.id().raw(){am+=count;}else if id==slate.id().raw(){sl+=count;}else{assert_eq!((id,count),(0,0));}}
   assert_eq!((sl,am),(mslate,mamber));ops+=1;
   if j%11==10 {let prev=s.horizon();let mut next=reopen(&p,&r,128,&b,C,FEET);assert_eq!(b,snap(&next));assert_eq!(next.place_ray(prev,amber),Err(Error::Stale));assert!(!next.info().dirty);s=next;reopened+=1;}
  }
 }
 assert!(crafts>0&&placements>0&&removes>0&&refusals>0);
 assert_eq!(ops,crafts+placements+removes+refusals);
 println!("INDEPENDENT {ops} real history ops, {crafts} crafts {placements} placements {removes} destructive removals {refusals} refusals and {reopened} exact checked pair reopens; native stock/model and NMIN raw counts exact");
}
