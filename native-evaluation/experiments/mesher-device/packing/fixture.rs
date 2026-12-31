use std::hint::black_box;
fn scene(n:usize,mode:u32)->(Vec<TerrainVertex>,Vec<u32>){
    let mut s=Vec::with_capacity(n*4); let mut ts=Vec::with_capacity(n);
    for i in 0..n {
        let x=(i%16)as f32; let y=((i>>8)%16)as f32; let z=((i>>4)%16)as f32;
        let bad=if mode>=20 { i==n-1 } else { match mode%7 {0=>false,1=>i%4==1,2=>i%4!=1,3=>true,4=>i>=n/2,5=>i<n/2,_=>i>0} };
        let y=y+if bad{0.5}else{0.0}; let t=0xffffff;
        for (j,(dx,dz)) in [(0,0),(0,1),(1,1),(1,0)].into_iter().enumerate(){
            let g=(i+j)%256; s.push(TerrainVertex{pos:[x+dx as f32,y,z+dz as f32],uv:[dx*32768,dz*32768],layer:i as u16,light:0x40f0,color:(0xff000000|g*0x10101) as u32});
        }
        ts.push(t);
    }(s,ts)
}
#[test] fn crosscheck(){
    let mut a=Vec::new(); let mut b=Vec::new();
    for &n in &[0,1,2,3,4,5,6,7,8,11,19,32,65,127,256,4095,4096,4097,8192,16385] {
        for p in [0,1,2,3,4,5,6,20] {let (s,t)=scene(n+2,p);
            for tl in [0,n/2,n,n+2] {for tail in 0..4{
                original::layout_into(&s[..4*n+tail],&t[..tl],&mut a);
                candidate::layout_into(&s[..4*n+tail],&t[..tl],&mut b);
                assert_eq!(a,b,"n={n} p={p} tl={tl} tail={tail}");
            }}
        }
    }
}
#[test] fn flag_prefix_boundaries(){
    let (mut a,mut b)=(Vec::new(),Vec::new());
    for n in [4097,4288,8191,8192,8193,32767,32768,32769,32769+192] {
        for mode in [0,2,5,6,20] {
            let (s,t)=scene(n,mode);
            for m in [n,n-1,n-192] {
                original::layout_into(&s,&t[..m],&mut a);
                candidate::layout_into(&s,&t[..m],&mut b);
                assert_eq!(a,b,"n={n} mode={mode} tint={m}");
                assert!(candidate::scratch()<=4096*24);
            }
        }
    }
}
// Linux/Android LP64 harness only; thread CPU excludes scheduling wait.
fn thread_ns()->u128{
    #[repr(C)] struct Ts{sec:i64,nsec:i64}
    unsafe extern "C" {fn clock_gettime(c:i32,t:*mut Ts)->i32;}
    let mut t=Ts{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);
    (t.sec as u128)*1_000_000_000+t.nsec as u128
}
#[derive(Clone,Copy)]
struct R {ns:u128, out:usize, tls:usize, len:usize}
fn run(variant:usize,s:&[TerrainVertex],t:&[u32],reps:usize,cold:bool)->R{
    // Each sample gets a fresh, joined worker so TLS cannot leak between cases or variants.
    std::thread::scope(|scope|scope.spawn(move||{
        let mut o=Vec::new();
        let f=if variant==0 {original::layout_into} else {candidate::layout_into};
        if !cold {f(s,t,&mut o);}
        let tm=thread_ns();
        for _ in 0..reps {f(black_box(s),black_box(t),black_box(&mut o)); black_box(&o);}
        let ns=(thread_ns()-tm)/reps as u128;
        R{ns,out:o.capacity()*24,tls:if variant==0 {original::scratch()} else {candidate::scratch()},len:o.len()}
    }).join().unwrap())
}
#[cfg(data_alloc)]
mod ledger {
    use std::alloc::{GlobalAlloc,Layout,System};
    use std::sync::atomic::{AtomicBool,AtomicIsize,AtomicUsize,Ordering::Relaxed};
    static ON:AtomicBool=AtomicBool::new(false);
    static BYTES:AtomicIsize=AtomicIsize::new(0); static HIGH:AtomicIsize=AtomicIsize::new(0);
    static ALLOCS:AtomicUsize=AtomicUsize::new(0); static REALLOCS:AtomicUsize=AtomicUsize::new(0);
    struct A;
    #[global_allocator]static G:A=A;
    fn record(delta:isize){let v=BYTES.fetch_add(delta,Relaxed)+delta;HIGH.fetch_max(v,Relaxed);}
    unsafe impl GlobalAlloc for A {
        unsafe fn alloc(&self,l:Layout)->*mut u8{let p=unsafe{System.alloc(l)};if !p.is_null()&&ON.load(Relaxed){ALLOCS.fetch_add(1,Relaxed);record(l.size() as isize)}p}
        unsafe fn dealloc(&self,p:*mut u8,l:Layout){if ON.load(Relaxed){record(-(l.size() as isize))}unsafe{System.dealloc(p,l)}}
        unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8{let q=unsafe{System.realloc(p,l,n)};if !q.is_null()&&ON.load(Relaxed){REALLOCS.fetch_add(1,Relaxed);record(n as isize-l.size() as isize)}q}
    }
    pub fn start(){BYTES.store(0,Relaxed);HIGH.store(0,Relaxed);ALLOCS.store(0,Relaxed);REALLOCS.store(0,Relaxed);ON.store(true,Relaxed);}
    pub fn stop()->(usize,usize,isize){ON.store(false,Relaxed);(ALLOCS.load(Relaxed),REALLOCS.load(Relaxed),HIGH.load(Relaxed))}
}
#[cfg(data_alloc)]
fn growth_test(){
    let (s,t)=scene(4096,6);
    for variant in 0..2 {
        let (a,r,h,o,tls)=std::thread::scope(|scope|scope.spawn(||{
            let f=if variant==0 {original::layout_into} else {candidate::layout_into};
            let mut o=Vec::new();
            f(&s[..8192],&t[..2048],&mut o);
            ledger::start();
            for n in 2049..=2304 {f(&s[..n*4],&t[..n],&mut o);}
            let (a,r,h)=ledger::stop();
            (a,r,h,o.capacity()*24,if variant==0 {original::scratch()}else{candidate::scratch()})
        }).join().unwrap());
        println!("growing_reject,warmed,{variant},{a},{r},{h},{o},{tls}");
    }
}
#[cfg(data_alloc)]
fn success_growth(){
    // Fresh-ish pooled output, followed by gradual accepted growth of full quads.
    // Keep the upstream and candidate capacity trajectories; no output allocations
    // should repeat just because a previous reject threw away speculative capacity.
    let (s,t)=scene(9000,0);
    for variant in 0..2 {for first in [2048,8192] {
        let (a,r,h,o,tls)=std::thread::scope(|scope|scope.spawn(||{
            let f=if variant==0 {original::layout_into} else {candidate::layout_into};
            let mut o=Vec::new(); f(&s[..first*4],&t[..first],&mut o);
            ledger::start();
            for n in first+1..=first+256 {f(&s[..n*4],&t[..n],&mut o);}
            let (a,r,h)=ledger::stop();
            (a,r,h,o.capacity()*24,if variant==0 {original::scratch()}else{candidate::scratch()})
        }).join().unwrap());
        println!("growing_success_{first},warmed,{variant},{a},{r},{h},{o},{tls}");
    }}
}
#[cfg(data_alloc)]
fn spill_growth(){
    for variant in 0..2 {
        let (a,r,h,o,tls)=std::thread::scope(|scope|scope.spawn(||{
            let (mut s,t)=scene(9000,0);
            let f=if variant==0 {original::layout_into} else {candidate::layout_into};
            let mut o=Vec::new();
            // Keep exactly one spill at the final quad for every increasing mesh.
            for v in &mut s[(8192-1)*4..8192*4] {v.pos[1]+=0.5;}
            f(&s[..8192*4],&t[..8192],&mut o);
            for v in &mut s[(8192-1)*4..8192*4] {v.pos[1]-=0.5;}
            assert_eq!(o.len(),8196);
            ledger::start();
            for n in 8193..=8448 {
                for v in &mut s[(n-1)*4..n*4] {v.pos[1]+=0.5;}
                f(&s[..n*4],&t[..n],&mut o);
                for v in &mut s[(n-1)*4..n*4] {v.pos[1]-=0.5;}
                assert_eq!(o.len(),n.next_multiple_of(4)+4);
            }
            let (a,r,h)=ledger::stop();
            (a,r,h,o.capacity()*24,if variant==0 {original::scratch()}else{candidate::scratch()})
        }).join().unwrap());
        println!("growing_last_spill_8192,warmed,{variant},{a},{r},{h},{o},{tls}");
    }
}
#[cfg(data_alloc)]
fn main(){
    println!("case,initial_output,variant,alloc_calls,realloc_calls,peak_extra_requested_bytes,output_capacity_bytes,tls_retained_bytes");
    growth_test(); success_growth(); spill_growth();
    for (name,mode) in [("grid",0),("quarter_spill",1),("threshold_reject",2),("all_spill",3),("late_spill",4),("early_spill",5),("one_hit_then_reject",6),("oversize_grid",7),("oversize_reject",13),("oversize_late_success",12),("giant_grid",14),("giant_late_success",19),("8192_last_spill",20),("16384_last_spill",21)] {
        let (s,t)=scene(if mode==20 {8192} else if mode==21 {16384} else if mode>=14 {32768} else if mode>=7 {8192} else {4096},mode);
        for variant in 0..2 {for state in ["empty","small","just_under_head","warmed"] {
            // The global ledger is enabled only around one operation with the controller joined.
            let (a,r,h,o,tls)=std::thread::scope(|scope|scope.spawn(||{
                let f=if variant==0 {original::layout_into} else {candidate::layout_into};
                let mut o=Vec::with_capacity(match state{"small"=>16,"just_under_head"=>4095,_=>0});
                if state=="warmed" {f(&s,&t,&mut o);}
                ledger::start(); f(black_box(&s),black_box(&t),black_box(&mut o)); let (a,r,h)=ledger::stop();
                (a,r,h,o.capacity()*24,if variant==0 {original::scratch()}else{candidate::scratch()})
            }).join().unwrap());
            println!("{name},{state},{variant},{a},{r},{h},{o},{tls}");
        }}
    }
}
#[cfg(not(any(data_alloc,count_packs)))]
fn main(){
    let samples=std::env::args().nth(1).unwrap().parse::<usize>().unwrap();
    println!("case,lifecycle,n,pair,order,orig_cpu_ns,cand_cpu_ns,orig_output_bytes,cand_output_bytes,orig_tls_bytes,cand_tls_bytes,output_slots");
    for (name,mode) in [("grid",0),("quarter_spill",1),("threshold_reject",2),("all_spill",3),("late_spill",4),("early_spill",5),("one_hit_then_reject",6),("oversize_grid",7),("oversize_reject",13),("oversize_late_success",12),("giant_grid",14),("giant_late_success",19),("8192_last_spill",20),("16384_last_spill",21)] {
        let filter=std::env::var("PACKING_CASES").unwrap_or_default();
        if !filter.is_empty()&&!filter.split(',').any(|x|x==name){continue;}
        for cold in [true,false] {
            let n=if mode==20 {8192} else if mode==21 {16384} else if mode>=14 {32768} else if mode>=7 {8192} else {4096}; let (s,t)=scene(n,mode);
            let (mut oa,mut ob)=(Vec::new(),Vec::new()); original::layout_into(&s,&t,&mut oa); candidate::layout_into(&s,&t,&mut ob); assert_eq!(oa,ob);
            for i in 0..samples {let rev=i%2;
                let runi=|v|run(v,&s,&t,if cold {1} else {8},cold);
                let (x,y)=if rev==0 {(runi(0),runi(1))}else {let y=runi(1);(runi(0),y)};
                assert_eq!(x.len,y.len); println!("{name},{},{n},{i},{},{},{},{},{},{},{},{}",if cold{"cold"}else{"warm"},if rev==0{"AB"}else{"BA"},x.ns,y.ns,x.out,y.out,x.tls,y.tls,x.len);
            }
        }
    }
}

#[cfg(count_packs)]
fn main(){
    println!("n,scene,previous_calls,new_calls,oracle_ok");
    for n in [8192,16384,32768,32769,65536] {for mode in [0,2,5,6,20] {
        let (s,t)=scene(n,mode);
        let a0=original::calls();let b0=candidate::calls();
        let (mut a,mut b)=(Vec::new(),Vec::new());
        original::layout_into(&s,&t,&mut a);candidate::layout_into(&s,&t,&mut b);
        assert_eq!(a,b);
        println!("{n},{mode},{},{},true",original::calls()-a0,candidate::calls()-b0);
    }}
}
