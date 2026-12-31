//! Source-coupled immutable Owner read-path benchmark. Same checked typed
//! resident world, identical deterministic query trace, no I/O/controller
//! or gameplay in measured region. Global source vs checked specialization
//! measured separately from precomputed section+index lookup.
#![allow(dead_code)]
mod owner;
use owner::{Registry,Owner,Limits,Format,Key,CELLS,HOT_BYTES};
use owner::codec::ColdSection;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(kind:i32,t:*mut Timespec)->i32;}
fn cpu()->u64{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
#[derive(Clone,Copy)]struct Case{label:&'static str,r:u8,mode:u8,center:Key,layer:i32}
#[derive(Clone,Copy)]struct Query{key:Key,index:usize,x:i32,y:i32,z:i32}
fn k(x:i32,z:i32)->Key{Key{x,z}}
fn prng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*h^(*h>>29)}
fn make(c:Case,key:Key,seed:u64)->[u16;CELLS]{
    let mut h=seed^(key.x as u64).rotate_left(19)^(key.z as u64);
    // Original synthetic, actual supported registry raw IDs incl extensions
    // and air; enough variation to detect address/local index mistakes.
    let ids=[0,1,2,3,4,9,72,256,257,258];
    std::array::from_fn(|i|ids[((prng(&mut h)^i as u64)%10)as usize])
}
fn populate<'r>(reg:&'r Registry,c:Case)->Owner<'r,false>{
    let n=(2*usize::from(c.r)+1).pow(2)*2+1;
    let mut w=Owner::new(reg,c.r,c.layer,Limits{max_owned_payloads:n,max_owned_payload_bytes:(n-1)*HOT_BYTES+owner::codec::MAX_BYTES}).unwrap();
    let req=w.begin_move(c.center,Format::Mcc1).unwrap();
    let keys=w.incoming(req).unwrap().to_vec();
    for key in keys{
        let cold=ColdSection::encode(reg,reg.fingerprint(),[key.x*16,c.layer*16,key.z*16],&make(c,key,0x77e43a9u64)).unwrap();
        w.stage(req,key,cold.bytes()).unwrap()
    }w.commit(req).unwrap();w
}
fn from_xyz(x:i32,y:i32,z:i32)->Query{
    let key=k(x.div_euclid(16),z.div_euclid(16));
    let index=(x.rem_euclid(16)+16*z.rem_euclid(16)+256*y.rem_euclid(16))as usize;
    Query{key,index,x,y,z}
}
fn trace(c:Case)->Vec<Query>{
    let mut h=0x98d077c2f8a1u64;let r=i32::from(c.r);let width=16*(2*r+1);
    let (bx,bz,y)=(c.center.x*16,c.center.z*16,c.layer*16);
    (0..65536usize).map(|i|{
        let a=prng(&mut h);let b=prng(&mut h);
        let (x,local_y,z)=match c.mode{
            // 4x3x4 neighborhoods around signed section corners, repeated
            // collision-like samples. No physical collision model implied.
            0=>(bx+(i%4)as i32-2,1+((i/4)%3)as i32,bz+((i/12)%4)as i32-2),
            // Linear short ray bursts across section seams and signed cells.
            1=>{let step=(i%32)as i32;let ray=(i/32)as i32;
                (bx-32+(ray%32)+step,((ray/32)%16),bz-16+((ray*7)%32))}
            // 80% resident random, 20% aliasing/missing far slot, exact
            // hashed distribution not actual player's camera trajectory.
            2=>{let miss=if a%5==0{width*11}else{0};(bx-r*16+(a%width as u64)as i32+miss,(b%16)as i32,bz-r*16+((b>>8)%width as u64)as i32)}
            3=>(bx-r*16+(a%width as u64)as i32,(b%16)as i32,bz-r*16+((b>>8)%width as u64)as i32),
            // All unloaded including exact modular aliases; i32 endpoints
            // included and are valid safe queries, not section origins.
            _=>if i%8==0{(i32::MIN,(b%16)as i32,i32::MAX)}
               else if i%8==1{(i32::MAX,(b%16)as i32,i32::MIN)}
               else{(bx-r*16+(a%width as u64)as i32+width*7,(b%16)as i32,bz-r*16+((b>>8)%width as u64)as i32-width*11)},
        };from_xyz(x,y+local_y,z)
    }).collect()
}
#[inline]fn absolute_view(w:&Owner<false>,q:Query,layer:i32)->Option<u16>{
    if q.y.div_euclid(16)!=layer{return None}
    let key=k(q.x.div_euclid(16),q.z.div_euclid(16));
    let index=(q.x.rem_euclid(16)+16*q.z.rem_euclid(16)+256*q.y.rem_euclid(16))as usize;
    w.view(key).map(|v|v.cells[index])
}
#[inline]fn query<const PATH:usize>(w:&Owner<false>,q:Query,layer:i32)->Option<u16>{
    match PATH{
        0=>w.view(q.key).map(|v|v.cells[q.index]),
        1=>w.view_cells(q.key).map(|v|v[q.index]),
        2=>w.cell(q.key,q.index).unwrap(),
        3=>absolute_view(w,q,layer),
        4=>w.block_cell(q.x,q.y,q.z),
        _=>unreachable!()
    }
}
fn value(v:Option<u16>)->u64{v.map(u64::from).unwrap_or(65536)}
fn fold(h:u64,v:u64)->u64{(h^v).wrapping_mul(0x100000001B3)}
fn check(w:&Owner<false>,c:Case,qs:&[Query])->(u64,usize){
    let mut hash=0xCBF29CE484222325u64;let mut misses=0;
    let r=i32::from(c.r);
    for q in qs.iter().copied(){
        // Independent signed division via i64 floor quotient and offset,
        // exact known rectangle membership; no hot/view query in oracle.
        let x=i64::from(q.x).div_euclid(16);let y=i64::from(q.y).div_euclid(16);let z=i64::from(q.z).div_euclid(16);
        let key=k(x as i32,z as i32);
        let idx=((i64::from(q.x)-16*x)+16*(i64::from(q.z)-16*z)+256*(i64::from(q.y)-16*y))as usize;
        assert_eq!((key,idx),(q.key,q.index));assert_eq!(idx<CELLS,true);
        let expected=if y==i64::from(c.layer)&&(c.center.x-r..=c.center.x+r).contains(&key.x)&&(c.center.z-r..=c.center.z+r).contains(&key.z){
            // Use validated stored view AND independently generated cell
            // data below outside timed path.
            Some(make(c,key,0x77e43a9u64)[idx])
        }else{None};
        for p in [query::<0>(w,q,c.layer),query::<1>(w,q,c.layer),query::<2>(w,q,c.layer),query::<3>(w,q,c.layer),query::<4>(w,q,c.layer)]{assert_eq!(p,expected)}
        misses+=usize::from(expected.is_none());hash=fold(hash,value(expected));
    }(hash,misses)
}
const REPS:usize=32;
#[derive(Debug)]struct Run{wall:u128,cpu:u64,digest:u64,misses:u64}
fn run<const PATH:usize>(w:&Owner<false>,qs:&[Query],layer:i32)->Run{
    // Equal warm-up on each path, outside measurement.
    for q in qs.iter().copied(){black_box(query::<PATH>(black_box(w),black_box(q),black_box(layer)));}
    let(mut digest,mut misses)=(0xCBF29CE484222325u64,0u64);
    let c0=cpu();let t=Instant::now();
    for _ in 0..REPS{
        for q in qs.iter().copied(){
            let v=query::<PATH>(black_box(w),black_box(q),black_box(layer));
            misses+=u64::from(v.is_none());digest=fold(digest,value(black_box(v)));
        }
    }
    let wall=t.elapsed().as_nanos();let cpu=cpu()-c0;Run{wall,cpu,digest,misses}
}
fn go(w:&Owner<false>,qs:&[Query],layer:i32,p:usize)->Run{match p{
    0=>run::<0>(w,qs,layer),1=>run::<1>(w,qs,layer),2=>run::<2>(w,qs,layer),3=>run::<3>(w,qs,layer),4=>run::<4>(w,qs,layer),_=>unreachable!()
}}
fn main(){
    let reg=Registry::new(&["native_demo:a","native_demo:b","native_demo:c"]).unwrap();
    let cases=[Case{label:"local_collision_r2",r:2,mode:0,center:k(-1,-1),layer:-2},
        Case{label:"ray_seams_r2",r:2,mode:1,center:k(0,0),layer:0},
        Case{label:"mixed_random_r7",r:7,mode:2,center:k(-200,300),layer:4},
        Case{label:"resident_random_r16",r:16,mode:3,center:k(1875000-16,-1875000+16),layer:-1875000},
        Case{label:"missing_alias_r2",r:2,mode:4,center:k(-100,-100),layer:1}];
    let names=["section_view","section_cells","section_cell","global_view","global_block"];
    println!("case,group,order,path,queries,wall_ns,thread_cpu_ns,misses,timed_digest,exact_trace_digest,resident_payload_bytes,owner_metadata_bytes,owner_inline_bytes");
    for c in cases{
        let w=populate(&reg,c);let qs=trace(c);let (or,missing)=check(&w,c,&qs);
        let m=w.memory();let inline=size_of::<Owner<'_,false>>();
        eprintln!("verified {} {} queries, {} missing",c.label,qs.len(),missing);
        for group in 0..20{
            let rotation=group%5;let reverse=(group/5)%2!=0;
            let order:Vec<_>=(0..5).map(|i|if reverse{(rotation+5-i)%5}else{(rotation+i)%5}).collect();
            let order_label:String=order.iter().map(|&i|char::from(b'A'+i as u8)).collect();
            let mut runs=Vec::new();
            for p in order{runs.push((p,go(&w,&qs,c.layer,p)))}
            let first=&runs[0].1;
            for (p,r) in &runs{
                assert_eq!((r.digest,r.misses),(first.digest,first.misses));assert_eq!(r.misses,missing as u64*REPS as u64);
                println!("{},{},{},{},{},{},{},{},{:016x},{:016x},{},{},{}",c.label,group,order_label,names[*p],
                    REPS*qs.len(),r.wall,r.cpu,r.misses,r.digest,or,m.resident_payload_bytes,m.metadata_backing_bytes,inline);
            }
        }
    }
}
