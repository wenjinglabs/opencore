use super::*;
use super::queue::{Sorted,Wheel};
fn lim(cap:usize)->CompactLimits{CompactLimits{max_peak_vector_bytes:cap,min_vector_saving_bytes:1}}
fn snapshot<K:Copy+Ord+std::fmt::Debug>(q:&Indexed<K>)->(u64,Option<u64>,Metrics,Backing,Vec<u32>,Vec<(Option<Event<K>>,u32)>,BTreeMap<K,u32>,u32){
    (q.now,q.next,q.metrics,q.backing(),q.heap.clone(),q.slots.iter().map(|s|match s{
        Slot::Occupied(n)=>(Some(n.event),n.position),Slot::Vacant{next}=>(None,*next),
    }).collect(),q.by_key.clone(),q.free)
}
fn ins(r:Result<Schedule<u32>,Error>)->Token<u32>{match r{Ok(Schedule::Inserted(t))=>t,_=>panic!()}}
fn fill(n:u32,live:u32)->(Indexed<u32>,Vec<Token<u32>>){
    let mut q=Indexed::new(100,n as usize+1).unwrap();let mut tokens=Vec::new();
    for i in 0..n{let t=ins(q.schedule(i,101+u64::from(i%31),(i%13)as i16-6));if i<live{tokens.push(t)}}
    for i in live..n{assert!(q.cancel(Token{key:i,serial:u64::from(i)}));}
    (q,tokens)
}
#[test]fn exact_budget_no_gain_pending_due_and_empty(){
    let (mut q,_)=fill(4096,37);
    let old=q.backing();let bytes=old.vector_backing_bytes;let new=vector_bytes::<u32>(37,37).unwrap();
    let before=snapshot(&q);
    assert_eq!(q.compact_live(lim(bytes+new-1)),Err(CompactError::Budget));assert_eq!(snapshot(&q),before);
    assert_eq!(q.compact_live(CompactLimits{max_peak_vector_bytes:usize::MAX,min_vector_saving_bytes:bytes-new+1}),Err(CompactError::NoGain));assert_eq!(snapshot(&q),before);
    let rep=q.compact_live(lim(bytes+new)).unwrap();
    assert_eq!(rep.live,37);assert_eq!(rep.prior_slots,4096);assert_eq!(rep.compact_slots,37);
    assert_eq!(rep.old_vector_bytes,bytes);assert_eq!(rep.new_vector_bytes,new);assert_eq!(rep.peak_vector_bytes,bytes+new);
    assert_eq!(q.backing().vacant,0);assert_eq!(q.backing().vector_backing_bytes,new);assert_eq!(q.metrics(),before.2);
    let after=snapshot(&q);assert_eq!(q.compact_live(lim(usize::MAX)),Err(CompactError::NoGain));assert_eq!(snapshot(&q),after);
    assert_eq!(q.advance(),Ok(101));let before=snapshot(&q);assert_eq!(q.compact_live(lim(usize::MAX)),Err(CompactError::PendingDue));assert_eq!(snapshot(&q),before);
    let mut empty=Indexed::<u32>::new(0,100).unwrap();assert_eq!(empty.compact_live(lim(usize::MAX)),Err(CompactError::EmptyUseRelease));
}
#[test]fn corrupt_shapes_and_serial_refuse_atomically(){
    for case in 0..9{
        let(mut q,_)=fill(128,4);
        match case{
            0=>q.heap[1]=q.heap[0],
            1=>{let id=q.heap[1];q.node_mut(id).position=0;},
            2=>{let key=q.node(q.heap[0]).event.key;q.by_key.insert(key,999);},
            3=>{let id=q.free;q.slots[id as usize]=Slot::Vacant{next:id};},
            4=>{let id=q.heap[0];q.node_mut(id).event.due=q.now-1;},
            5=>{let id=q.heap[0];q.node_mut(id).event.serial=q.next.unwrap();},
            6=>{q.free=NONE;},
            7=>{let id=q.heap[3];q.node_mut(id).event.due=0;},
            _=>{
                // Duplicate serial different keys with distinct due
                // to preserve heap structure; detected in new scratch.
                let mut found=None;
                for i in 0..q.heap.len(){for j in i+1..q.heap.len(){
                    let a=q.heap[i];let b=q.heap[j];
                    if q.node(a).event.due!=q.node(b).event.due{found=Some((a,b));break}
                }if found.is_some(){break}}
                let (a,b)=found.unwrap();let serial=q.node(a).event.serial;q.node_mut(b).event.serial=serial;
                assert!(q.validate_compaction_shape().is_ok());
            }
        }
        let before=snapshot(&q);assert_eq!(q.compact_live(lim(usize::MAX)),Err(CompactError::Corrupt));assert_eq!(snapshot(&q),before);
    }
}
#[test]fn same_token_order_after_compaction_and_future_reuse(){
    let (mut a,tokens)=fill(2048,64);
    let (mut b,other)=fill(2048,64);assert_eq!(tokens,other);
    let old_nodes:Vec<_>=a.heap.iter().map(|&id|a.node(id).event).collect();
    let report=a.compact_live(lim(usize::MAX)).unwrap();assert!(report.new_vector_bytes<report.old_vector_bytes);
    let new_nodes:Vec<_>=a.heap.iter().map(|&id|a.node(id).event).collect();assert_eq!(old_nodes,new_nodes);
    for &t in tokens.iter().filter(|t|t.key%3==0){
        assert_eq!(a.cancel(t),b.cancel(t));assert!(!a.cancel(t));
        let z=a.schedule(t.key,666,-19);assert_eq!(z,b.schedule(t.key,666,-19));
    }
    for t in 0..2000u32{
        let x=a.schedule(3000+t,700+u64::from(t%128),((t%7)as i16)-3);
        let y=b.schedule(3000+t,700+u64::from(t%128),((t%7)as i16)-3);assert_eq!(x,y);
    }
    for _ in 100..900{
        while let Some(e)=a.pop_due(){
            assert_eq!(Some(e),b.pop_due());
            if e.key<50{let z=a.schedule(e.key,a.now(),-80);assert_eq!(z,b.schedule(e.key,b.now(),-80));
                assert_eq!(a.pop_due(),b.pop_due());}
        }
        assert_eq!(b.pop_due(),None);assert_eq!(a.advance(),b.advance());
    }
    assert_eq!(a.now(),b.now());assert_eq!(a.len(),0);assert_eq!(b.len(),0);assert_eq!(a.next,b.next);assert_eq!(a.metrics(),b.metrics());
}
#[test]fn composite_keys_randomized_compact_and_exact_replay(){
    #[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]struct Key(i32,i32,u8);
    let mut seed=0xe126adf123u64;let mut r=||{seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1);seed^(seed>>29)};
    for start in [0,63,u64::MAX-10000]{
        let mut a=Indexed::new(start,257).unwrap();let mut b=Sorted::new(start,257).unwrap();let mut w=Wheel::new(start,257).unwrap();
        let mut tokens=Vec::new();let mut successes=0;
        for i in 0..80000{
            let x=r();let k=Key((x%31)as i32-15,((x>>9)%31)as i32-15,((x>>19)%5)as u8);
            match x%10{
                0..=4=>{
                    let due=a.now().saturating_add(if i%13==0{0}else{x%4096});let p=((x>>45)%31)as i16-15;
                    let z=a.schedule(k,due,p);assert_eq!(z,b.schedule(k,due,p));assert_eq!(z,w.schedule(k,due,p));
                    if let Ok(Schedule::Inserted(t))=z{tokens.push(t)}
                },
                5 if !tokens.is_empty()=>{let t=tokens[(r()as usize)%tokens.len()];let z=a.cancel(t);assert_eq!(z,b.cancel(t));assert_eq!(z,w.cancel(t));},
                6=>{let z=a.pop_due();assert_eq!(z,b.pop_due());assert_eq!(z,w.pop_due());},
                7=>{let z=a.advance();assert_eq!(z,b.advance());assert_eq!(z,w.advance());},
                _=>{
                    let before=snapshot(&a);let x=a.compact_live(lim(if i%7==0{0}else{usize::MAX}));
                    if x.is_ok(){successes+=1;assert_eq!(a.now(),before.0);assert_eq!(a.next,before.1);assert_eq!(a.metrics(),before.2);assert_eq!(a.len(),before.3.live);assert!(a.validate_compaction_shape().is_ok())}
                    else{assert_eq!(snapshot(&a),before);}
                },
            }
            assert_eq!(a.now(),b.now());assert_eq!(a.now(),w.now());assert_eq!(a.len(),b.len());assert_eq!(a.len(),w.len());
            if i%1000==0&&tokens.len()>100{for t in tokens.drain(..tokens.len()/2){let z=a.cancel(t);assert_eq!(z,b.cancel(t));assert_eq!(z,w.cancel(t));}}
        }
        assert!(successes>0);
        for t in tokens{let z=a.cancel(t);assert_eq!(z,b.cancel(t));assert_eq!(z,w.cancel(t));}
        assert_eq!(a.len(),0);assert!(a.release_empty_capacity());
    }
}
