// SPDX-License-Identifier: Apache-2.0
//! Original isolated observer-pulse model. Not a general redstone simulator.
//! One watched boolean state; changes before pulse and during pulse coalesce.
//! Every authoritative game tick advances exactly one; no callback skipping.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error { Bounds, TickOverflow }
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub struct Node { pub watched: bool, pub powered: bool, pub due: Option<u64> }
impl Node {
    pub fn edit(&mut self,now:u64,value:bool)->Result<bool,Error>{
        if self.watched==value{return Ok(false)}
        let first=self.due.is_none();
        // Reserve both two-tick edges before mutation.
        let due=if first{now.checked_add(4).ok_or(Error::TickOverflow)?;Some(now+2)}else{self.due};
        self.watched=value;self.due=due;Ok(true)
    }
    fn advance(&mut self,now:u64)->bool{
        if self.due!=Some(now){return false}
        if self.powered{self.powered=false;self.due=None}
        else{self.powered=true;self.due=Some(now.checked_add(2).expect("reserved off edge"))}
        true
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub struct Work{pub visited:u32,pub edges:u32}
pub struct Bank<const ACTIVE:bool,const ADAPT:bool=false>{nodes:Vec<Node>,active:Vec<u64>,clock:u64,active_count:usize}
impl<const ACTIVE:bool,const ADAPT:bool> Bank<ACTIVE,ADAPT>{
    pub fn new(count:usize,clock:u64)->Result<Self,Error>{
        if !(1..=4096).contains(&count){return Err(Error::Bounds)}
        Ok(Self{nodes:vec![Node::default();count],active:if ACTIVE{vec![0;(count+63)/64]}else{Vec::new()},clock,active_count:0})
    }
    pub fn nodes(&self)->&[Node]{&self.nodes}
    pub fn clock(&self)->u64{self.clock}
    pub fn bytes(&self)->usize{self.nodes.capacity()*size_of::<Node>()+self.active.capacity()*size_of::<u64>()}
    fn update_bit(&mut self,i:usize){
        if ACTIVE{let bit=1u64<<(i%64);let was=self.active[i/64]&bit!=0;let now=self.nodes[i].due.is_some();
            if now{self.active[i/64]|=bit}else{self.active[i/64]&=!bit}
            if ADAPT&&was!=now{if now{self.active_count+=1}else{self.active_count-=1}}
        }
    }
    pub fn edit(&mut self,i:usize,value:bool)->Result<bool,Error>{
        let n=self.nodes.get_mut(i).ok_or(Error::Bounds)?;
        let was=n.due.is_some();let result=n.edit(self.clock,value)?;if ACTIVE&&!was&&n.due.is_some(){self.update_bit(i)}Ok(result)
    }
    pub fn step(&mut self)->Result<Work,Error>{
        let now=self.clock.checked_add(1).ok_or(Error::TickOverflow)?;
        let mut w=Work::default();
        if ACTIVE&&(!ADAPT||self.active_count*4<self.nodes.len()){
            for g in 0..self.active.len(){let mut bits=self.active[g];while bits!=0{
                let bit=bits.trailing_zeros()as usize;bits&=bits-1;let i=g*64+bit;
                w.visited+=1;if self.nodes[i].advance(now){w.edges+=1;if self.nodes[i].due.is_none(){self.update_bit(i)}}
            }}
        }else{
            for i in 0..self.nodes.len(){w.visited+=1;if self.nodes[i].advance(now){w.edges+=1;if ACTIVE&&self.nodes[i].due.is_none(){self.update_bit(i)}}}
        }
        self.clock=now;Ok(w)
    }
    pub fn invariant(&self)->bool{(!ACTIVE||!ADAPT||self.active_count==self.nodes.iter().filter(|n|n.due.is_some()).count())&&self.nodes.iter().enumerate().all(|(i,n)|{
        (!n.powered||n.due.is_some())&&n.due.is_none_or(|t|t>self.clock)&&
        (!ACTIVE||((self.active[i/64]>>(i%64))&1!=0)==n.due.is_some())
    })}
}
#[cfg(test)]mod tests{
use super::*;
#[test]fn actual_isolated_traces(){
    let mut b=Bank::<true>::new(1,100).unwrap();let mut value=false;
    // Three actual observed 11-sample traces. Only relative authored
    // actions/boolean states, not world or source log data.
    for changes in [&[0][..],&[0,1][..],&[0,3][..]]{
        for offset in 0..11{
            if offset>0{b.step().unwrap();}
            if changes.contains(&offset){value=!value;b.edit(0,value).unwrap();}
            assert_eq!(b.nodes()[0].powered,(2..4).contains(&offset));
            assert_eq!(b.nodes()[0].watched,value);assert!(b.invariant());
        }
    }
}
#[test]fn exact_randomized_independent_timeline(){
    let mut rand=0x73aebf22u32;fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    let mut a=Bank::<false>::new(137,0).unwrap();let mut b=Bank::<true>::new(137,0).unwrap();let mut adaptive=Bank::<true,true>::new(137,0).unwrap();
    // Independent scalar absolute on/off phase oracle; no due enum.
    let mut watched=[false;137];let mut first=[None;137];
    for tick in 0..50000u64{
        for _ in 0..(r(&mut rand)%9){let i=r(&mut rand)as usize%137;let v=r(&mut rand)&1==1;
            let changed=watched[i]!=v;if changed{watched[i]=v;if first[i].is_none(){first[i]=Some(tick)}}
            assert_eq!(a.edit(i,v),Ok(changed));assert_eq!(b.edit(i,v),Ok(changed));assert_eq!(adaptive.edit(i,v),Ok(changed));
        }
        assert_eq!(a.nodes(),b.nodes());assert_eq!(a.nodes(),adaptive.nodes());assert!(a.invariant()&&b.invariant()&&adaptive.invariant());
        for i in 0..137{let expect=first[i].is_some_and(|t|tick>=t+2&&tick<t+4);assert_eq!(a.nodes()[i].powered,expect);assert_eq!(a.nodes()[i].watched,watched[i]);}
        let aw=a.step().unwrap();let bw=b.step().unwrap();assert_eq!(aw.edges,bw.edges);assert_eq!(aw.edges,adaptive.step().unwrap().edges);
        for f in &mut first{if f.is_some_and(|t|tick+1==t+4){*f=None}}
    }
}
#[test]fn limits_and_overflow_are_atomic(){
    for count in [0,4097]{assert!(matches!(Bank::<true>::new(count,0),Err(Error::Bounds)))}
    let mut b=Bank::<true>::new(65,u64::MAX-4).unwrap();assert_eq!(b.edit(65,true),Err(Error::Bounds));b.edit(64,true).unwrap();b.edit(64,false).unwrap();
    for _ in 0..4{b.step().unwrap();assert!(b.invariant())}
    let n=b.nodes().to_vec();assert_eq!(b.edit(64,true),Err(Error::TickOverflow));assert_eq!(b.step(),Err(Error::TickOverflow));assert_eq!(b.nodes(),n);assert_eq!(b.clock(),u64::MAX);
}
}
