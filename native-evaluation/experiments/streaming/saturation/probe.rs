fn mix(h:&mut u64,n:u64){*h=h.wrapping_mul(0x100000001b3).wrapping_add(n);}
fn sumkey(k:Key)->u64{(k.0 as u32 as u64)<<32|(k.1 as u32 as u64)}
fn selected_hash(s:&Scratch,h:&mut u64){
 mix(h,s.light.len()as u64);
 for &(r,x,z) in &s.light{mix(h,r as u64);mix(h,sumkey((x,z)));}
 mix(h,s.candidates.len()as u64);
 for &(r,x,z,v) in &s.candidates{mix(h,r as u64);mix(h,sumkey((x,z)));mix(h,v.0 as u64);}
}
fn state_hash(w:&World,q:&Sched,h:&mut u64){
 let mut keys=w.dirty_light.iter().copied().collect::<Vec<_>>();keys.sort_unstable();mix(h,keys.len()as u64);for k in keys{mix(h,sumkey(k));}
 let mut keys=w.dirty_sections.columns().collect::<Vec<_>>();keys.sort_unstable();mix(h,keys.len()as u64);for(k,v)in keys{mix(h,sumkey(k));mix(h,v.0 as u64);}
 let mut keys=q.waiting.iter().copied().collect::<Vec<_>>();keys.sort_unstable();mix(h,keys.len()as u64);for(x,y,z)in keys{mix(h,sumkey((x,z)));mix(h,y as u64);}
}
fn setup(size:i32)->(Sched,World,Scratch){
 let mut w=World{chunks:Default::default(),dirty_light:Default::default(),dirty_sections:Dirty(Default::default())};
 let mut q=Sched{workers:2,lighting:Lights{items:Default::default(),checks:0.into()},meshing:Len(0),upload_backlog:0,waiting:Default::default(),lit:Lit{items:Default::default(),checks:0.into()},decorated:Default::default(),protos:Default::default(),center:(0,0),dist:0.into(),lr:0.into()};
 for z in -1..=size{for x in -1..=size{let k=(x,z);w.chunks.insert(k,Chunk{dynamic_pending:false});q.lit.items.insert(k);}}
 for z in 0..size{for x in 0..size{w.dirty_light.insert((x,z));w.dirty_sections.0.insert((x,z),Sections(5));}}
 (q,w,Scratch{light:vec![],gone:vec![],candidates:vec![],columns:vec![]})
}
fn set_regime(q:&mut Sched,l:bool,m:bool,t:usize){
 q.lighting.items.clear();let n=if l{8+t%4}else{t%5};
 for i in 0..n{q.lighting.items.insert((i as i32-2,0),i as u64);}
 if m{q.meshing=Len(40);q.upload_backlog=24+t%4}else{q.meshing=Len(t%13);q.upload_backlog=t%3;}
}
fn times()->u64{#[repr(C)]struct Ts{i:i64,n:i64}unsafe extern "C"{fn clock_gettime(id:i32,p:*mut Ts)->i32;}
 let mut v=Ts{i:0,n:0}; assert_eq!(unsafe{clock_gettime(3,&mut v)},0);(v.i as u64)*1000000000+v.n as u64}
fn run(which:&str,size:i32,ticks:usize,verify:bool)->(u64,u64,usize,usize,usize,usize,usize,u64){
 let(mut q,mut w,mut s)=setup(size);let(mut h,mut ns)=(0u64,0);let mut peak=0;let mut timeseries=Vec::new();
 for t in 0..ticks{
 let (l,m)=match which{"full"=>(true,true),"light_full"=>(true,false),"mesh_full"=>(false,true),"alternating"=>(t%5<3,t%7<4),"open"=>(false,false),"edge"=>(t%4<2,t%3==0),_=>panic!()};
 set_regime(&mut q,l,m,t);q.center=if which=="edge" && t%4==0{(-120,-120)}else{((t%size as usize)as i32,(t*3%size as usize)as i32)};
 if which=="edge"{
   let k=((t*7%size as usize)as i32,(t*3%size as usize)as i32);let n=(k.0+1,k.1);
   w.dirty_light.insert(k);w.dirty_sections.0.insert(k,Sections(0x80000003));if t%5==0{w.chunks.remove(&k);}else{w.chunks.insert(k,Chunk{dynamic_pending:t%3==0});}
   if t%2==0{q.lit.items.remove(&n);}else{q.lit.items.insert(n);}
   if t%9==0{w.chunks.remove(&n);q.decorated.insert(n);q.protos.insert(n,if t%2==0{Some(())}else{None});}
 }
 let start=times();q.pass(&mut w,&mut s);let d=times()-start;ns+=d;timeseries.push(d);
 let bytes=s.light.capacity()*size_of::<(i64,i32,i32)>()+s.candidates.capacity()*size_of::<(i64,i32,i32,Sections)>();peak=peak.max(bytes);
 selected_hash(&s,&mut h);if verify{state_hash(&w,&q,&mut h);}
 }
 timeseries.sort_unstable();(h,ns,q.lr.get(),q.dist.get(),q.lit.checks.get(),q.lighting.checks.get(),peak,timeseries[(ticks*99).div_ceil(100)-1])
}
fn main(){
 let mode=std::env::args().nth(1).unwrap_or_else(||"bench".into());
 if mode=="qa"{let mut h=0;for size in [1,2,3,7,16]{for mode in ["full","open","alternating","light_full","mesh_full","edge"]{let (r,..)=run(mode,size,64,true);mix(&mut h,r);}}println!("1920 ticks, digest {h:016x}");return;}
 for k in ["full","open","alternating","light_full","mesh_full","edge"]{let(h,ns,lr,dist,lit,lighting,peak,p99)=run(k,32,48,false);println!("{k},{h:016x},{ns},{lr},{dist},{lit},{lighting},{peak},{p99}");}
}
