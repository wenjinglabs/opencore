use std::collections::{BinaryHeap,HashMap,HashSet};
use std::sync::{Arc,Mutex,Weak};
use std::sync::atomic::{AtomicUsize,Ordering};
type K=(i32,i32,i32); type FxHashMap<K,V>=HashMap<K,V>; type FxHashSet<K>=HashSet<K>;
type Cell=Arc<AtomicUsize>;
struct Region { watched:Option<(Weak<Shared>,Cell,Cell)> }
impl Drop for Region { fn drop(&mut self) {
    if let Some((w,all,locked))=&self.watched {
        all.fetch_add(1,Ordering::SeqCst);
        if let Some(s)=w.upgrade() {
            if s.queue.try_lock().is_err(){locked.fetch_add(1,Ordering::SeqCst);}
        }
    }
}}
enum Job { Mesh(i32,i32,i32,Arc<Region>,u64,()), Save(u64), Free(u64), Light(u64), Generate(u64), Decorate(u64), Finish(u64), LightView(u64) }
/* QUEUED */
struct Shared {queue:Mutex<BinaryHeap<Queued>>}
struct State {shared:Arc<Shared>,meshing:FxHashMap<K,u64>}
impl State{ /* WRAPPER */ }
/* HELPER */
/* RANK */
/* RELEASE */
type Row=(i64,u64,u8,K,u64);
fn row(q:&Queued)->Row{
    let (t,k,e)=match &q.job{
     Job::Mesh(x,y,z,_,s,_) => (0,(*x,*y,*z),*s),
     Job::Save(id)=>(1,(0,0,0),*id), Job::Free(id)=>(2,(0,0,0),*id),
     Job::Light(id)=>(3,(0,0,0),*id), Job::Generate(id)=>(4,(0,0,0),*id), Job::Decorate(id)=>(5,(0,0,0),*id),
     Job::Finish(id)=>(6,(0,0,0),*id), Job::LightView(id)=>(7,(0,0,0),*id)};
 (q.priority,q.order,t,k,e)
}
fn mk(order:u64,t:u8,k:K,epoch:u64,priority:i64,reg:Arc<Region>)->Queued{
 let at=if matches!(t,1|2){None}else{Some((k.0,k.2))};
 let job=match t{0=>Job::Mesh(k.0,k.1,k.2,reg,epoch,()),1=>Job::Save(order),2=>Job::Free(order),3=>Job::Light(order),
 4=>Job::Generate(order),5=>Job::Decorate(order),6=>Job::Finish(order),_=>Job::LightView(order)};
 Queued{priority:if at.is_none(){i64::MIN}else{priority},at,bias:priority%3,order,job}
}
fn rng(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
fn main(){
 // Full key including y matters. Orders distinct even when priorities collide.
 // Vary pop-before-prune boundary; a removed/changed epoch can't accept old done.
 let mut tests=0;let mut popped_before=0;let mut rejected_popped=0;let mut retained=0;let mut stale=0;let mut same=0;
 for seed in 1..=16384u64{
 let mut r=seed;let mut q=BinaryHeap::new();let mut latest=HashMap::new();let region=Arc::new(Region{watched:None});
 let count=(rng(&mut r)%35)as usize;
 for i in 0..count{
   let k=((rng(&mut r)%3)as i32,(rng(&mut r)%3)as i32,(rng(&mut r)%2)as i32);
   let t=if rng(&mut r)%3==0{1+(rng(&mut r)%7)as u8}else{0};let seq=i as u64+1;
   if t==0{latest.insert(k,seq);}
   let p=(rng(&mut r)%3) as i64; q.push(mk(seq,t,k,seq,p,region.clone()));
 }
 if seed%4==0{rank_again(&mut q, |x,z|i64::from(x+z));}
 if seed%7==0{let gone=HashSet::from([(0,0)]);release_columns(&mut q,&gone);latest.retain(|&(x,_,z),_|!gone.contains(&(x,z)));}
 let mut active=vec![];for _ in 0..rng(&mut r)%5{if let Some(item)=q.pop(){active.push(row(&item));}}
 if seed%11==0{latest.clear();}else if seed%3==0 {latest.remove(&(0,0,0));}
 let stale_row=|j:&Row| j.2==0&&latest.get(&j.3)!=Some(&j.4);
 let mut expected=q.iter().map(row).collect::<Vec<_>>();expected.sort_unstable_by_key(|j|(j.0,j.1));
 let (removed,kept):(Vec<_>,Vec<_>)=expected.into_iter().partition(stale_row);
 let drop_vec=take_superseded_meshes(&mut q,&latest);
 let mut rem=drop_vec.iter().map(row).collect::<Vec<_>>();rem.sort_unstable_by_key(|j|(j.0,j.1));assert_eq!(rem,removed);
 let after=std::iter::from_fn(||q.pop().map(|x|row(&x))).collect::<Vec<_>>();assert_eq!(after,kept);
 popped_before+=active.len();rejected_popped+=active.iter().filter(|x|stale_row(x)).count();
 retained+=kept.len();stale+=removed.len();same+=usize::from(removed.is_empty());tests+=1;
 }
 println!("independent heap snapshots {tests}, kept {retained}, removed stale {stale}, scans without retirement {same}; pre-sweep pops {popped_before}, already-popped stale meshes {rejected_popped}");
 let shared=Arc::new(Shared{queue:Mutex::new(BinaryHeap::new())});
 let mut state=State{shared:shared.clone(),meshing:HashMap::new()};
 let all=Arc::new(AtomicUsize::new(0));let locked=Arc::new(AtomicUsize::new(0));let tracked=||Arc::new(Region{watched:Some((Arc::downgrade(&shared),all.clone(),locked.clone()))});
 let r=tracked(); let external=r.clone(); let k=(1,2,3);
 {let mut h=shared.queue.lock().unwrap();h.push(mk(1,0,k,1,3,tracked()));h.push(mk(2,0,k,2,2,r));h.push(mk(3,0,k,3,1,tracked()));}
 state.meshing.insert(k,3);state.prune_superseded_meshes();
 assert_eq!(shared.queue.lock().unwrap().len(),1); assert_eq!(all.load(Ordering::SeqCst),1);assert_eq!(locked.load(Ordering::SeqCst),0);
 drop(external);state.meshing.clear();state.prune_superseded_meshes();
 assert_eq!(all.load(Ordering::SeqCst),3);assert_eq!(locked.load(Ordering::SeqCst),0);
 println!("payload final drops outside queue mutex; an external Arc keeps a retired region alive until its own release");
}
