use std::{
    collections::{BinaryHeap,HashMap,HashSet}, hash::{BuildHasherDefault,DefaultHasher},
    sync::{Arc,Mutex}, hint::black_box,
};
type FxHashMap<K,V> = HashMap<K,V,BuildHasherDefault<DefaultHasher>>;
type FxHashSet<K> = HashSet<K,BuildHasherDefault<DefaultHasher>>;
type Key=(i32,i32,i32);
#[derive(Debug)]struct Snapshot(u64);
#[derive(Debug,Clone)]enum Job{ Mesh(i32,i32,i32,Arc<Snapshot>,u64,()), Save(u64),Free(u64),Generate(i32,i32),Light(i32,i32),Other(u64) }
/*SOURCE_ORDERED*/
struct Shared{queue:Mutex<BinaryHeap<Queued>>}
struct Reg;
impl Reg{fn notify(&self){}}
struct State{
    shared:Shared,jobs:Reg,order:u64,sequence:u64,center:(i32,i32),
    meshing:FxHashMap<Key,u64>,visible:FxHashMap<Key,u64>,work:u64,stale:u64,nonmesh:u64,scans:u64,scan_items:u64,mesh_prune_debt:usize,
}
impl State{
    fn fresh()->Self{Self{shared:Shared{queue:Mutex::new(BinaryHeap::new())},jobs:Reg,order:0,sequence:0,center:(0,0),meshing:Default::default(),visible:Default::default(),work:0,stale:0,nonmesh:0,scans:0,scan_items:0,mesh_prune_debt:0}}
    fn distance(&self,x:i32,z:i32)->i64{(i64::from(x-self.center.0)).pow(2)+(i64::from(z-self.center.1)).pow(2)}
    /*SOURCE_SUBMIT*/
    fn enqueue(&mut self,key:Key,snap:Arc<Snapshot>)->bool{self.sequence+=1;let (x,sy,z)=key;let seq=self.sequence;
        let replaced=self.meshing.insert(key,seq).is_some();
        self.submit(Some((x,z)),0,Job::Mesh(x,sy,z,snap,seq,()));replaced}
    fn should_sweep(&mut self,n:usize)->bool{
        if n==0||!cfg!(candidate){return false;}if !cfg!(debt){return true;}
        let d=self.mesh_prune_debt.saturating_add(n);
        d>=8 && d>=self.shared.queue.get_mut().unwrap().len().div_ceil(8)
    }
    fn force(&mut self){
        #[cfg(all(candidate,not(debt)))]self.prune_superseded_meshes();
        #[cfg(debt)]self.prune_superseded_meshes(true);
    }
    fn prune<const TRACK:bool>(&mut self,replacements:usize){
        #[cfg(candidate)]if replacements!=0{
            if TRACK && self.should_sweep(replacements){self.scans+=1;self.scan_items+=self.shared.queue.get_mut().unwrap().len() as u64;}
            #[cfg(not(debt))]self.prune_superseded_meshes();
            #[cfg(debt)]{
                self.mesh_prune_debt=self.mesh_prune_debt.saturating_add(replacements);
                self.prune_superseded_meshes(false);
            }
        }
    }
    fn done(&mut self,q:Queued){match q.job{
        Job::Mesh(x,sy,z,r,seq,_)=>{self.work+=1;black_box(r.0);let k=(x,sy,z);if self.meshing.get(&k)==Some(&seq){self.meshing.remove(&k);self.visible.insert(k,seq);}else{self.stale+=1;}}
        _=>self.nonmesh+=1,
    }}
    fn pop(&mut self)->Option<Queued>{self.shared.queue.lock().unwrap().pop()}
    fn drain(&mut self,n:usize){for _ in 0..n{let Some(q)=self.pop() else {break;};self.done(q)}}
    fn digest(&self)->u64{let mut v:Vec<_>=self.visible.iter().collect();v.sort_unstable();v.into_iter().fold(self.nonmesh,|d,(k,v)|d.rotate_left(5)^(*v).wrapping_mul(37)^(k.0 as u64).rotate_left(11)^(k.1 as u64).rotate_left(23)^k.2 as u64)}
}
/*SOURCE_HELPERS*/
fn epoch(q:&Queued)->Option<(Key,u64)>{match &q.job{Job::Mesh(x,sy,z,_,seq,_)=>Some(((*x,*sy,*z),*seq)),_=>None}}
fn qa(){
    let mut s=State::fresh();let mut checks=0;
    // Old work popped before the coordinator acquires the queue lock must still be rejected by the mailbox epoch check.
    s.enqueue((2,3,1),Arc::new(Snapshot(1)));let old=s.pop().unwrap();
    let r=s.enqueue((2,3,1),Arc::new(Snapshot(2)));assert!(r);s.prune::<true>(usize::from(r));
    let new=s.pop().unwrap();s.done(new);s.done(old);assert_eq!(s.stale,1);assert_eq!(s.visible[&(2,3,1)],2);
    // Local far-sweep: only the latest mesh epoch map loses the far column.
    let mut far=State::fresh();
    for k in [(0,1,0),(5,1,0),(5,2,0)]{far.enqueue(k,Arc::new(Snapshot(11)));}
    far.submit(Some((5,0)),0,Job::Generate(5,0));far.submit(None,0,Job::Save(12));far.submit(None,0,Job::Free(13));
    let before=far.meshing.len();far.meshing.retain(|k,_|k.0!=5);
    #[cfg(preflight)]if far.meshing.len()!=before{far.force();}
    assert_eq!(far.shared.queue.get_mut().unwrap().len(),if cfg!(preflight){4}else{6});
    far.drain(usize::MAX);assert_eq!(far.nonmesh,3);assert_eq!(far.visible.len(),1);assert_eq!(far.stale,if cfg!(preflight){0}else{2});
    for round in 0..128u64{
        let mut s=State::fresh();let mut seed=round+1;
        let next=|x:&mut u64|{*x^=*x<<13;*x^=*x>>7;*x^=*x<<17;*x};
        for pass in 0..20u64{
            let mut replaced=0usize;
            for i in 0..24u64{
                let a=next(&mut seed);
                let k=((a%8)as i32,((a>>4)%8)as i32,((a>>16)%3)as i32);
                match a%13{
                    0=>s.submit(None,-2,Job::Save(i)),1=>s.submit(None,1,Job::Free(i)),
                    2=>s.submit(Some((k.0,k.2)),2,Job::Generate(k.0,k.2)),3=>s.submit(Some((k.0,k.2)),1,Job::Light(k.0,k.2)),
                    _=>replaced+=usize::from(s.enqueue(k,Arc::new(Snapshot(i+pass*24)))),
                }
            }
            if pass%6==0{s.center=(pass as i32,1);let c=s.center;rank_again(s.shared.queue.get_mut().unwrap(),|x,z|(i64::from(x-c.0)).pow(2)+i64::from(z-c.1).pow(2));}
            if pass%7==0{
                let g:FxHashSet<_>=[(2,0),(4,1)].into_iter().collect();s.meshing.retain(|&(x,_,z),_|!g.contains(&(x,z)));release_columns(s.shared.queue.get_mut().unwrap(),&g);
            }
            let sweep=s.should_sweep(replaced);
            let mut expected:Vec<_>=s.shared.queue.get_mut().unwrap().iter().filter(|q|!sweep||epoch(q).is_none_or(|(k,e)|s.meshing.get(&k)==Some(&e))).map(|q|(q.priority,q.order)).collect();
            expected.sort_unstable();
            s.prune::<true>(replaced);
            let mut actual=Vec::new();let mut popped=Vec::new();
            while let Some(q)=s.pop(){actual.push((q.priority,q.order));popped.push(q);}
            assert_eq!(actual,expected);let mut queue:BinaryHeap<Queued>=popped.into_iter().collect();std::mem::swap(s.shared.queue.get_mut().unwrap(),&mut queue);
            s.drain(5);checks+=1;
        }
        s.meshing.clear();s.force();
        #[cfg(candidate)]assert!(s.shared.queue.get_mut().unwrap().iter().all(|q|epoch(q).is_none()));
        s.drain(usize::MAX);
    }
    println!("{} batch/priority/forget comparisons; race and reload checks passed",checks);
}
#[cfg(target_os="linux")]
fn now()->u64{#[repr(C)]struct T{sec:i64,ns:i64}unsafe extern "C"{fn clock_gettime(c:i32,t:*mut T)->i32;}let mut t=T{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1_000_000_000+t.ns as u64}
#[cfg(not(target_os="linux"))]fn now()->u64{0}
fn run<const TRACK:bool>(name:&str,nons:usize,passes:usize,keys:usize,workers:usize,shared:bool)->(u64,Vec<u64>){
    let mut s=State::fresh();
    for i in 0..nons{s.submit(Some((10000,10000)),0,Job::Generate(i as i32,1))}
    let mut worker_has=None;let mut max_q=0;let mut max_mesh=0;let mut max_regions=0;let mut bytes=0;let mut timer=0;
    for p in 0..passes{
        let t=now();let mut replaced=0usize;
        let mut region:Option<Arc<Snapshot>>=None;
        for k in 0..keys{
            let snap=if shared{
                if k%16==0 {region=Some(Arc::new(Snapshot((p*keys+k)as u64)));}
                region.as_ref().unwrap().clone()
            }else{Arc::new(Snapshot((p*keys+k)as u64))};
            replaced+=usize::from(s.enqueue(((k/16)as i32,(k%16)as i32,0),snap));
        }
        s.prune::<TRACK>(replaced);timer+=now()-t;
        // Sampling is OUTSIDE measured time. Count distinct modeled regions, not actual bytes in Arc<Chunk>.
        {let heap=s.shared.queue.get_mut().unwrap();let mut regions=FxHashSet::default();let mut mesh=0;
            for q in heap.iter(){if let Job::Mesh(_,_,_,r,_,_)=&q.job{regions.insert(Arc::as_ptr(r)as usize);mesh+=1;}}
            max_q=max_q.max(heap.len());max_mesh=max_mesh.max(mesh);max_regions=max_regions.max(regions.len());bytes=bytes.max(heap.capacity()*std::mem::size_of::<Queued>());}
        let t=now();if name=="worker_has_old" {
            let q=s.pop().expect("latest mesh");assert!(epoch(&q).is_some());if let Some(prev)=worker_has.replace(q){s.done(prev);}
        }else{s.drain(workers);}timer+=now()-t;
    }
    let t=now();if let Some(q)=worker_has{s.done(q)}s.drain(usize::MAX);timer+=now()-t;
    assert!(s.meshing.is_empty());assert_eq!(s.visible.len(),keys);
    (s.digest(),vec![timer,s.work,s.stale,s.nonmesh,max_q as _,max_mesh as _,max_regions as _,bytes as _,s.scans,s.scan_items])
}
fn main(){if std::env::args().nth(1).as_deref()==Some("qa"){qa();return}
    println!("case,cpu_ns,mesh_dispatch,stale_done,nonmesh_dispatch,peak_post_batch_queue,peak_post_batch_mesh,peak_post_batch_unique_regions,peak_mock_heap_capacity_bytes,prune_calls,scanned_queue_entries,final_digest");
    for (name,non,passes,keys,workers,shared) in [("hot_key",0,512,1,0,false),("dirty_wave",0,128,96,15,true),("clean_drain",0,256,64,64,false),("mixed_deep",4096,64,1,0,false),("mixed_shallow",96,128,24,8,true),("worker_has_old",4096,64,1,0,false)]{
        let (digest,clock)=run::<false>(name,non,passes,keys,workers,shared);let (d,mut row)=run::<true>(name,non,passes,keys,workers,shared);assert_eq!(d,digest);row[0]=clock[0];print!("{name}");for x in row{print!(",{x}")}println!(",{digest:016x}");
    }
}
