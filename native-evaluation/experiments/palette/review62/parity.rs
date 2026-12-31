#![allow(dead_code)]
#[path="../dev62/upstream/crates/horizon-core/src/storage.rs"] mod storage;
#[path="../dev62/upstream/crates/horizon-core/src/paletted.rs"] mod old;
#[path="../dev62/candidate/paletted.rs"] mod new;
fn compare(x:&old::PalettedContainer,y:&new::PalettedContainer,v:&[u32]){
    assert_eq!(x.to_wire(),y.to_wire()); assert_eq!(x.bits(), y.bits()); assert_eq!(x.heap_bytes(), y.heap_bytes()); assert_eq!(x.uniform(),y.uniform());
    let (a,b)=(x.pack(),y.pack());
    assert_eq!((a.bits,&a.palette,&a.data),(b.bits,&b.palette,&b.data));
    for (i,e) in v.iter().enumerate() { assert_eq!(x.get(i),*e); assert_eq!(y.get(i),*e); }
}
fn run(n:usize) -> usize {
    let (a,b) = if n==4096 {(old::Strategy::blocks(16),new::Strategy::blocks(16))} else {(old::Strategy::biomes(16),new::Strategy::biomes(16))};
    let mut cases=0;
    for id in [0,7,65535] {
        let patterns = [0usize,1,2,3,4,5,6,7];
        for op in patterns {
            let mut v = vec![id;n];
            match op {
                1=>v[0]=id^1, 2=>v[1]=id^1,3=>v[n/2]=id^1,4=>v[n-1]=id^1,
                5=>for i in 0..n {v[i]=(i%17) as u32;},
                6=>for i in 0..n {v[i]=(i%257) as u32;},
                7=>for i in 0..n {v[i]=(i*47%19) as u32;},_=>()
            }
            let mut x=old::PalettedContainer::from_values(a,&v); let mut y=new::PalettedContainer::from_values(b,&v);
            compare(&x,&y,&v);
            for (i,w) in [(0,31),(n/2,35),(n-1,51)] {assert_eq!(x.set(i,w),v[i]);assert_eq!(y.set(i,w),v[i]);v[i]=w;}
            compare(&x,&y,&v); cases+=1;
        }
    }
    // The upstream public-length invariant is preserved (and precedes indexing).
    for bad in [0,n-1,n+1] { let v=vec![0;bad]; assert!(std::panic::catch_unwind(||old::PalettedContainer::from_values(a,&v)).is_err()); assert!(std::panic::catch_unwind(||new::PalettedContainer::from_values(b,&v)).is_err());}
    cases
}
fn main(){std::panic::set_hook(Box::new(|_|{})); let count=run(64)+run(4096); println!("independent_case_pairs={} checked_each_before_after_edits=true invalid_lengths_per_implementation=6",count);}
