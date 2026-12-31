type FxHashSet<K>=std::collections::HashSet<K>;
/* HELPER */
struct State{shared:Arc<Shared>}
impl State {fn forget(&self,gone:&FxHashSet<(i32,i32)>){/* LOCK */}}
fn obj(order:u64,at:Option<(i32,i32)>,gate:Guard,t:u64)->Queued{
 let j=if at.is_none(){if t%2==0{Job::Save(order)}else{Job::Free(gate)}}else{match t%6{0=>Job::Mesh(gate),1=>Job::Light(gate),2=>Job::Generate(gate),3=>Job::LightView(gate),4=>Job::Finish(gate),_=>Job::Decorate(gate)}};
 Queued{priority:at.map_or(i64::MIN,|(x,z)|i64::from(x+z)%4),bias:0,at,order,job:j}
}
fn main(){
 let argv=std::env::args().nth(1).unwrap();let candidate=argv=="candidate";
 let mut kept_total=0;let mut cases=0;
 for pattern in 0usize..32 {for mask in 0usize..64{
  let gone:FxHashSet<_>=(0..6).filter(|k|mask&(1<<k)!=0).map(|k|(k/3,k%3)).collect();
  let mut items=vec![];for i in 0u64..31{let at=if (i as usize+pattern)%9==0{None}else{let k=(i as usize*3+pattern+i as usize/3)%6;Some(((k/3)as i32,(k%3)as i32))};items.push(obj(i,at,Guard(None),i+pattern as u64));}
  let mut expected=items.iter().filter(|q|q.at.is_none_or(|pos|!gone.contains(&pos))).map(|q|(q.priority,q.order)).collect::<Vec<_>>();expected.sort();
  let st=State{shared:Arc::new(Shared{queue:Mutex::new(BinaryHeap::from(items)),aborted:AtomicBool::new(false)})};st.forget(&gone);
  let mut h=st.shared.queue.lock().unwrap();let all=std::iter::from_fn(||h.pop().map(|q|(q.priority,q.order))).collect::<Vec<_>>();assert_eq!(all,expected);kept_total+=all.len();cases+=1;
 }}
 // Suspend the last owner of a cancelled payload inside its destructor and ask a polling worker about the lock.
 let shared=Arc::new(Shared{queue:Mutex::new(BinaryHeap::new()),aborted:AtomicBool::new(false)});
 let st=State{shared:shared.clone()};let(up,ready)=mpsc::channel();let(go,wait)=mpsc::channel();
 {let mut h=shared.queue.lock().unwrap();h.push(obj(1,None,Guard(None),0));h.push(obj(2,Some((3,3)),Guard(Some((up,wait))),0));h.push(obj(3,Some((5,5)),Guard(None),1));}
 let th=thread::spawn(move||st.forget(&[(3,3)].into_iter().collect()));ready.recv_timeout(LIMIT).expect("no destructor");
 let val=shared.queue.try_lock().ok().map(|mut h|h.pop().unwrap().order);
 go.send(()).unwrap();th.join().unwrap();if candidate{assert_eq!(val,Some(1));}else{assert_eq!(val,None);}
 println!("{argv}: {cases} save/free/position/gone-mask combinations; {kept_total} surviving rows kept original priority/order; gate poll obtained order {:?}",val);
}
