use super::*;
use super::observer::Bank;
#[test]fn three_actual_controlled_traces_and_order(){
    for start in [100,101,102,103]{
        let mut a=DueWheel::<false>::new(1,start).unwrap();let mut b=DueWheel::<true>::new(1,start).unwrap();
        let mut watched=false;
        for changes in [&[0][..],&[0,1][..],&[0,3][..]]{
            for t in 0..=10{
                let mut aa=[u16::MAX;2];let mut bb=[u16::MAX;2];
                if t!=0{
                    let x=a.step_ordered(&mut aa).unwrap();let y=b.step_ordered(&mut bb).unwrap();assert_eq!(x,y);assert_eq!(aa,bb);
                    assert_eq!(x.edges,u32::from(t==2||t==4));assert_eq!(aa[0],if t==2||t==4{0}else{u16::MAX});
                }
                if changes.contains(&t){watched=!watched;a.edit(0,watched).unwrap();b.edit(0,watched).unwrap();}
                assert_eq!(a.nodes(),b.nodes());assert!(a.invariant()&&b.invariant());assert_eq!(a.nodes()[0].watched,watched);assert_eq!(a.nodes()[0].powered,(2..4).contains(&t));
            }
        }
    }
}
fn r(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
#[test]fn exact_all_node_states_and_ascending_edge_order(){
    for (n,ticks,start) in [(1,50_000,0),(63,20_000,1),(64,20_000,2),(65,20_000,3),(137,50_000,11),(4096,1200,301)]{
        let mut a=Bank::<false,false>::new(n,start).unwrap();let mut b=Bank::<true,false>::new(n,start).unwrap();let mut c=Bank::<true,true>::new(n,start).unwrap();
        let mut d=DueWheel::<false>::new(n,start).unwrap();let mut e=DueWheel::<true>::new(n,start).unwrap();
        // Independent absolute pulse-on/off interval; no buckets/active
        // sets, exact phase at each sample and next edge from first edit.
        let mut watched=vec![false;n];let mut starts=vec![None;n];let mut rng=0x452a92d863bac01bu64;
        let(mut td,mut te)=(vec![u16::MAX;n+1],vec![u16::MAX;n+1]);
        for rel in 0..ticks{
            let now=start+rel;
            let edits=if rel%31==0{n}else{(r(&mut rng)%13)as usize};
            for j in 0..edits{
                let i=if edits==n{j}else{(r(&mut rng)%n as u64)as usize};
                let value=if edits==n{!watched[i]}else{r(&mut rng)&1==0};
                let changed=watched[i]!=value;
                if changed{watched[i]=value;if starts[i].is_none(){starts[i]=Some(now);}}
                assert_eq!(a.edit(i,value),Ok(changed));assert_eq!(b.edit(i,value),Ok(changed));assert_eq!(c.edit(i,value),Ok(changed));assert_eq!(d.edit(i,value),Ok(changed));assert_eq!(e.edit(i,value),Ok(changed));
            }
            for i in 0..n{
                let on=starts[i].is_some_and(|s|now>=s+2&&now<s+4);
                let due=starts[i].map(|s|if now<s+2{s+2}else{s+4});
                let expected=Node{watched:watched[i],powered:on,due};
                assert_eq!(a.nodes()[i],expected);assert_eq!(d.nodes()[i],expected);assert_eq!(e.nodes()[i],expected);
            }
            assert_eq!(a.nodes(),b.nodes());assert_eq!(a.nodes(),c.nodes());assert!(a.invariant()&&b.invariant()&&c.invariant()&&d.invariant()&&e.invariant());
            let expected:Vec<_>=starts.iter().enumerate().filter_map(|(i,s)|s.is_some_and(|s|now+1==s+2||now+1==s+4).then_some(i as u16)).collect();
            td.fill(u16::MAX);te.fill(u16::MAX);
            let x=d.step_ordered(&mut td).unwrap();let y=e.step_ordered(&mut te).unwrap();assert_eq!(x,y);assert_eq!(td,te);
            assert_eq!(&td[..x.edges as usize],&expected);assert!(td[x.edges as usize..].iter().all(|&v|v==u16::MAX));assert_eq!(x.visited,x.edges);
            assert_eq!(a.step().unwrap().edges,x.edges);assert_eq!(b.step().unwrap().edges,x.edges);assert_eq!(c.step().unwrap().edges,x.edges);
            for s in &mut starts{if s.is_some_and(|s|now+1==s+4){*s=None}}
        }
        assert_eq!(d.nodes(),a.nodes());assert_eq!(e.nodes(),a.nodes());
    }
}
#[test]fn limits_trace_preflight_and_exact_max_overflow(){
    for n in [0,4097,usize::MAX]{assert!(matches!(DueWheel::<true>::new(n,0),Err(Error::Bounds)))}
    for start in [u64::MAX-7,u64::MAX-6,u64::MAX-5,u64::MAX-4]{
        let mut w=DueWheel::<true>::new(65,start).unwrap();
        assert_eq!(w.edit(65,true),Err(Error::Bounds));
        for i in 0..65{w.edit(i,true).unwrap();}
        assert_eq!(w.step().unwrap(),Work::default());
        let state=w.nodes().to_vec();let counts=w.pending_counts();let clock=w.clock();let bits=w.bits.clone();let words=w.words;
        let mut too_short=[u16::MAX;64];assert_eq!(w.step_ordered(&mut too_short),Err(Error::Bounds));
        assert_eq!(w.nodes(),state);assert_eq!(w.pending_counts(),counts);assert_eq!(w.clock(),clock);assert_eq!(w.bits,bits);assert_eq!(w.words,words);assert!(too_short.iter().all(|&i|i==u16::MAX));
        let mut trace=[u16::MAX;66];let work=w.step_ordered(&mut trace).unwrap();assert_eq!(work.edges,65);
        assert_eq!(&trace[..65],&(0..65).collect::<Vec<u16>>());assert_eq!(trace[65],u16::MAX);assert!(w.nodes().iter().all(|n|n.powered));
        // Actual changed watch before/during pulse does not change due
        // and can happen even if idle reservation would now overflow.
        for i in 0..65{let due=w.nodes()[i].due;assert!(w.edit(i,false).unwrap());assert_eq!(w.nodes()[i].due,due)}
        assert_eq!(w.step().unwrap(),Work::default());assert_eq!(w.step().unwrap().edges,65);assert!(w.invariant());
        while w.clock()<u64::MAX{assert_eq!(w.step().unwrap(),Work::default())}
        let old=w.nodes().to_vec();let count=w.counts;assert_eq!(w.edit(0,true),Err(Error::TickOverflow));
        assert_eq!(w.edit(0,false),Ok(false));assert_eq!(w.step(),Err(Error::TickOverflow));assert_eq!(w.nodes(),old);assert_eq!(w.counts,count);assert_eq!(w.clock(),u64::MAX);assert!(w.invariant());
    }
}
