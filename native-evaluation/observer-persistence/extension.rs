// SPDX-License-Identifier: Apache-2.0
// Appended only to the exact pinned original observer Bank source in a
// temporary build. No changes to the approved Bank or live gameplay.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SnapError{Identity,Format,Crc,State,Overflow,Bounds,Allocation}
const SNAP_HEAD:usize=36;
const SNAP_MAX:usize=4096;
#[path="snapshot_crc.rs"]mod observer_snapshot_crc;
fn snap_crc(b:&[u8])->u32{observer_snapshot_crc::checksum(b)}
impl<const ACTIVE:bool,const ADAPT:bool> Bank<ACTIVE,ADAPT>{
    /// Original isolated observer state only. Same absolute clock, relative
    /// future delay in 1..2 ticks. Caller-local exact world identity binding,
    /// not authentication or a general Minecraft scheduled-event codec.
    pub fn encode_snapshot(&self,world:[u8;16])->Result<Vec<u8>,SnapError>{
        if world==[0;16]{return Err(SnapError::Identity)}
        if !self.invariant()||!(1..=SNAP_MAX).contains(&self.nodes.len()){return Err(SnapError::State)}
        let size=SNAP_HEAD+self.nodes.len()+4;let mut bytes=Vec::new();
        bytes.try_reserve_exact(size).map_err(|_|SnapError::Allocation)?;
        if bytes.capacity()>SNAP_HEAD+SNAP_MAX+4{return Err(SnapError::Bounds)}
        bytes.extend_from_slice(b"OPS1");bytes.extend_from_slice(&[1,0,0,0]);bytes.extend_from_slice(&world);
        bytes.extend_from_slice(&self.clock.to_le_bytes());bytes.extend_from_slice(&(self.nodes.len()as u32).to_le_bytes());
        for n in &self.nodes{
            let remaining=if let Some(d)=n.due{let r=d.checked_sub(self.clock).ok_or(SnapError::State)?;
                if !(1..=2).contains(&r)||(!n.powered&&d.checked_add(2).is_none()){return Err(SnapError::State)}r as u8
            }else{if n.powered{return Err(SnapError::State)}0};
            bytes.push(u8::from(n.watched)|(u8::from(n.powered)<<1)|(remaining<<2));
        }
        bytes.extend_from_slice(&snap_crc(&bytes).to_le_bytes());Ok(bytes)
    }
    pub fn decode_snapshot(input:&[u8],world:[u8;16])->Result<Self,SnapError>{
        if world==[0;16]{return Err(SnapError::Identity)}
        if input.len()<SNAP_HEAD+4||input.len()>SNAP_HEAD+SNAP_MAX+4||&input[..4]!=b"OPS1"||input[4..8]!=[1,0,0,0]{return Err(SnapError::Format)}
        if input[8..24]!=world{return Err(SnapError::Identity)}
        let clock=u64::from_le_bytes(input[24..32].try_into().unwrap());let n=u32::from_le_bytes(input[32..36].try_into().unwrap())as usize;
        if !(1..=SNAP_MAX).contains(&n)||input.len()!=SNAP_HEAD+n+4{return Err(SnapError::Bounds)}
        if snap_crc(&input[..input.len()-4])!=u32::from_le_bytes(input[input.len()-4..].try_into().unwrap()){return Err(SnapError::Crc)}
        let records=&input[SNAP_HEAD..input.len()-4];
        fn parse(b:u8,clock:u64)->Result<Node,SnapError>{
            if b&0xf0!=0{return Err(SnapError::Format)}
            let watched=b&1!=0;let powered=b&2!=0;let r=b>>2;
            if r>2||r==0&&powered{return Err(SnapError::State)}
            let due=if r==0{None}else{let d=clock.checked_add(u64::from(r)).ok_or(SnapError::Overflow)?;
                if !powered{d.checked_add(2).ok_or(SnapError::Overflow)?;}Some(d)};
            Ok(Node{watched,powered,due})
        }
        // All record flags and future edges validated before allocation.
        for &b in records{parse(b,clock)?;}
        let mut nodes=Vec::new();nodes.try_reserve_exact(n).map_err(|_|SnapError::Allocation)?;
        if nodes.capacity()>SNAP_MAX{return Err(SnapError::Bounds)}
        nodes.extend(records.iter().map(|&b|parse(b,clock).expect("prevalidated")));
        let mut active=Vec::new();
        if ACTIVE{let words=(n+63)/64;active.try_reserve_exact(words).map_err(|_|SnapError::Allocation)?;
            if active.capacity()>SNAP_MAX/64{return Err(SnapError::Bounds)}active.resize(words,0);}
        let mut bank=Bank::<ACTIVE,ADAPT>{nodes,active,clock,active_count:0};
        for i in 0..n{bank.update_bit(i)}
        debug_assert!(bank.invariant());Ok(bank)
    }
}
#[cfg(test)]mod snapshot_tests{
use super::*;
fn world()->[u8;16]{[0x41;16]}
fn repair(b:&mut[u8]){let n=b.len();let sum=snap_crc(&b[..n-4]);b[n-4..].copy_from_slice(&sum.to_le_bytes());}
#[test]fn authored_actual_pending_relative_tick(){
    // Actual independently observed vanilla isolated pending observer
    // at one elapsed tick was saved with relative delay1/priority0.
    // Original model uses only its known isolated event, not priority.
    let mut a=Bank::<false>::new(1,83).unwrap();a.edit(0,true).unwrap();a.step().unwrap();
    let raw=a.encode_snapshot(world()).unwrap();assert_eq!(a.clock(),84);assert_eq!(a.nodes()[0].due,Some(85));assert_eq!(raw[SNAP_HEAD],5);
    let mut b=Bank::<true,true>::decode_snapshot(&raw,world()).unwrap();
    assert_eq!(b.encode_snapshot(world()).unwrap(),raw);
    for _ in 0..4{assert_eq!(a.step().unwrap().edges,b.step().unwrap().edges);assert_eq!(a.nodes(),b.nodes());}
    assert!(!b.nodes()[0].powered);assert_eq!(b.nodes()[0].due,None);
}
#[test]fn random_reopen_all_modes(){
    let mut a=Bank::<false>::new(137,0).unwrap();let mut seed=0xabcdef01u32;
    fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    for t in 0..40000{for _ in 0..r(&mut seed)%7{let i=r(&mut seed)as usize%137;let v=r(&mut seed)&1==1;a.edit(i,v).unwrap();}
        if t%127==0{
            let wire=a.encode_snapshot(world()).unwrap();let mut b=Bank::<true,false>::decode_snapshot(&wire,world()).unwrap();let mut c=Bank::<true,true>::decode_snapshot(&wire,world()).unwrap();let mut flat=Bank::<false>::decode_snapshot(&wire,world()).unwrap();
            assert_eq!(a.nodes(),b.nodes());assert_eq!(a.nodes(),c.nodes());assert_eq!(a.nodes(),flat.nodes());
            for _ in 0..5{assert_eq!(b.step().unwrap().edges,c.step().unwrap().edges);flat.step().unwrap();assert_eq!(b.nodes(),c.nodes());assert_eq!(b.nodes(),flat.nodes());assert!(b.invariant()&&c.invariant())}
            assert_eq!(b.encode_snapshot(world()).unwrap(),c.encode_snapshot(world()).unwrap());
        }a.step().unwrap();
    }
}
#[test]fn hostile_and_exact_size(){
    let mut a=Bank::<true>::new(4096,0).unwrap();for i in 0..4096{if i%3==0{a.edit(i,true).unwrap();}}
    let b=a.encode_snapshot(world()).unwrap();assert_eq!(b.len(),4136);assert_eq!(Bank::<true>::decode_snapshot(&b,world()).unwrap().nodes(),a.nodes());
    for flag in [0x04|0x08,0x10,2,0xff]{let mut x=b.clone();x[SNAP_HEAD]=flag;repair(&mut x);assert!(Bank::<true>::decode_snapshot(&x,world()).is_err())}
    let mut x=b.clone();x[SNAP_HEAD]^=1;assert!(matches!(Bank::<true>::decode_snapshot(&x,world()),Err(SnapError::Crc)));
    assert!(matches!(Bank::<true>::decode_snapshot(&b,[0x42;16]),Err(SnapError::Identity)));
    let mut x=b.clone();x[24..32].copy_from_slice(&(u64::MAX-1).to_le_bytes());repair(&mut x);assert!(matches!(Bank::<true>::decode_snapshot(&x,world()),Err(SnapError::Overflow)));
    let mut x=b.clone();x[32..36].copy_from_slice(&4097u32.to_le_bytes());repair(&mut x);assert!(matches!(Bank::<true>::decode_snapshot(&x,world()),Err(SnapError::Bounds)));
}
}
