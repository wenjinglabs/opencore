// Compares exact ordered callbacks against the literal set of drawable quads.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Runs { n: usize, arr: [(u32,u32);14] }
impl Runs {
    fn new()->Self {Self{n:0,arr:[(0,0);14]}}
    fn add(&mut self, f:u32,n:u32) {
        assert!(n>0);
        self.arr[self.n]=(f,n);
        self.n+=1;
    }
}
fn oracle(e:[u32;14],g:bool,s:bool,p:u8,mask:u8)->Runs {
    // Enumerate the slots rather than call upstream slot(), merge adjacent selected intervals.
    // Intervals (instead of materializing each quad) support u32::MAX quads.
    let mut r=Runs::new(); let mut end=0;
    for i in 0..14usize {
        let begin=end;
        end=e[i];
        assert!(end>=begin);
        let (b,cut)=if g { (i%7,i>=7) } else { (i/2,(i&1)!=0) };
        if end>begin && mask&(1<<b)!=0 && (!s || p==0 || (p==2)==cut) {
            if r.n>0 && r.arr[r.n-1].0+r.arr[r.n-1].1==begin {
                r.arr[r.n-1].1=end-r.arr[r.n-1].0;
            } else { r.add(begin,end-begin); }
        }
    }
    r
}
fn compare(e:[u32;14],g:bool,s:bool,p:u8,planes:[f32;7],eye:[f32;3],lo:f32,kind:Option<u8>) {
    let h=1.0/16.0;
    let tests=[eye[0]>planes[0]-h,eye[2]>planes[1]-h,true,eye[1]>planes[3]-h,
               eye[2]<planes[4]+h,eye[0]<planes[5]+h,lo<planes[6]+h];
    let m=(if kind==Some(128){Some(127)} else if kind==Some(129){None}else{kind}).unwrap_or_else(||tests.iter().enumerate().fold(0,|m,(i,&v)|m|(u8::from(v)<<i)));
    let exp=oracle(e,g,s,p,m);
    let a=baseline::run(e,g,s,p,planes,eye,lo,kind);
    let b=candidate::run(e,g,s,p,planes,eye,lo,kind);
    assert_eq!(a,exp,"baseline: ends={e:?} grouped={g} split={s} part={p} mask={m}");
    assert_eq!(b,exp,"candidate: ends={e:?} grouped={g} split={s} part={p} mask={m}");
}
fn malformed() {
    let mut cases=0;let mut rng=1u64;let mut rand=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng as u32};
    for i in 0..4096 {
        let mut e=std::array::from_fn(|_|rand()%75);
        if i%2==0 {e[(i%7)*2+1]=if i%7==0 {0} else {e[(i%7)*2-1]};}
        if i%3==0 {e[i%14]=u32::MAX;}
        for g in [true,false] {for s in [true,false] {for p in 0..3u8 {
            for mask in [0,127,(rand()as u8)&127] {
                assert_eq!(baseline::malformed(e,g,s,p,mask),candidate::malformed(e,g,s,p,mask));
                cases+=1;
            }
        }}}
    }
    println!("release malformed synthetic table comparisons={cases}; compatibility check only, not an ingress validator");
}
fn main() {
    if std::env::args().nth(1).as_deref()==Some("malformed") {malformed(); return;}

    let mut masked=0u64;
    // All occupied/empty slot patterns, including a hidden empty bucket between visible quads,
    // mixed opaque/cutout, mixed single/multiquad lengths; test ALL possible masks not just real cameras.
    for occupied in 0..(1u32<<14) {
        let mut t=0;
        let e=std::array::from_fn(|i| {if occupied&(1<<i)!=0 {t+=(1+i%3) as u32} t});
        for m in 0..128 {
            for g in [false,true] {for s in [false,true] {for p in 0..3 {
               compare(e,g,s,p,[0.;7],[0.;3],0.,Some(m));masked+=1;
            }}}
        }
        // Every layout/part against two complementary masks, rotated by occupied.
        for g in [false,true] {for s in [false,true] {for p in 0..3u8 {for m in [((occupied*53)&127) as u8,(!(occupied*53)&127) as u8] {
           compare(e,g,s,p,[0.0;7],[0.0;3],0.0,Some(m)); masked+=1;
        }}}}
    }
    // Public visible_from: exact strict margin at both signs, NaN on either side, infinities,
    // signed zero and reflected low distinct from y. All layouts tested; include very large ends.
    let vals=[f32::NEG_INFINITY,-16.,-0.0625,f32::from_bits(0xbd800001),-0.0,0.,0.0625,
              f32::from_bits(0x3d800001),16.,f32::INFINITY,f32::NAN];
    let ends=[[0;14], [1,1,1,3,3,5,5,5,6,6,6,8,8,9],
              [0,1,1,1,1,1,1,1,1,1,1,u32::MAX-2,u32::MAX-1,u32::MAX]];
    let plane_sets=[[0.;7],[0.,0.25,0.,-0.25,0.,-1.,1.],
                    [f32::NAN,f32::INFINITY,-0.,f32::NEG_INFINITY,f32::NAN,0.,-0.]];
    let mut cameras=0;
    for e in ends {for q in plane_sets {for &x in &vals {for &y in &vals {for &z in &vals {
        for &lo in &[y,-16.0,0.0625,f32::NAN] {for g in [true,false] {for s in [true,false] {for p in 0..3u8 {
            compare(e,g,s,p,q,[x,y,z],lo,None);cameras+=1;
        }}}}
    }}}}}
    let mut convenience=0;
    for e in ends {for planes in plane_sets {for g in [true,false] {for s in [true,false] {for p in 0..3 {
        compare(e,g,s,p,planes,[0.0;3],0.0,Some(128)); convenience+=1;
        if p==0 {for &x in &vals {let eye=[x,x,-x];compare(e,g,s,0,planes,eye,x,Some(129));convenience+=1;}}
    }}}}}
    println!("explicit public every/visible callbacks={convenience}");
    println!("side callbacks matched exact BA/oracle; masked cases={masked} public-camera cases={cameras}");
}
