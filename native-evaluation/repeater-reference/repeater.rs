// SPDX-License-Identifier: Apache-2.0
//! Original isolated repeater timing model, not general redstone.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Bounds,Delay,TickOverflow}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Node{delay:u8,pub input:bool,pub powered:bool,pub due:Option<u64>}
impl Node{
    fn new(delay:u8)->Result<Self,Error>{
        if ![2,4,8].contains(&delay){return Err(Error::Delay)}
        Ok(Self{delay,input:false,powered:false,due:None})
    }
    pub fn delay(&self)->u8{self.delay}
    fn edit(&mut self,now:u64,input:bool)->Result<bool,Error>{
        if self.input==input{return Ok(false)}
        // Reserve possible stretched falling edge before mutation.
        let due=if self.due.is_none()&&input!=self.powered{
            now.checked_add(u64::from(self.delay)*2).ok_or(Error::TickOverflow)?;
            Some(now+u64::from(self.delay))
        }else{self.due};
        self.input=input;self.due=due;Ok(true)
    }
    fn advance(&mut self,now:u64)->bool{
        if self.due!=Some(now){return false}
        self.due=None;
        if self.powered{
            if self.input{return false}
            self.powered=false;true
        }else{
            self.powered=true;
            if !self.input{self.due=Some(now.checked_add(u64::from(self.delay)).expect("reserved stretched edge"))}
            true
        }
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Work{pub visited:u32,pub edges:u32}
pub struct Bank<const WHEEL:bool,const SLOTS:usize=8>{nodes:Vec<Node>,clock:u64,phase:[Vec<u64>;SLOTS],summary:[u64;SLOTS]}
impl<const WHEEL:bool,const SLOTS:usize> Bank<WHEEL,SLOTS>{
    pub fn new(delays:&[u8],clock:u64)->Result<Self,Error>{
        if ![8,16].contains(&SLOTS)||!(1..=4096).contains(&delays.len()){return Err(Error::Bounds)}
        let nodes=delays.iter().copied().map(Node::new).collect::<Result<Vec<_>,_>>()?;
        let phase=std::array::from_fn(|_|if WHEEL{vec![0;(nodes.len()+63)/64]}else{Vec::new()});
        Ok(Self{nodes,clock,phase,summary:[0;SLOTS]})
    }
    pub fn nodes(&self)->&[Node]{&self.nodes}
    pub fn clock(&self)->u64{self.clock}
    pub fn bytes(&self)->usize{self.nodes.capacity()*size_of::<Node>()+self.phase.iter().map(|x|x.capacity()*size_of::<u64>()).sum::<usize>()}
    fn insert(&mut self,i:usize,due:u64){
        if WHEEL{let k=(due%SLOTS as u64)as usize;let word=i/64;let bit=1u64<<(i%64);
            debug_assert_eq!(self.phase[k][word]&bit,0);self.phase[k][word]|=bit;self.summary[k]|=1u64<<word;}
    }
    pub fn edit(&mut self,i:usize,input:bool)->Result<bool,Error>{
        let n=self.nodes.get_mut(i).ok_or(Error::Bounds)?;
        let was=n.due;let r=n.edit(self.clock,input)?;
        if WHEEL&&was.is_none(){if let Some(d)=n.due{self.insert(i,d);}}
        Ok(r)
    }
    pub fn step(&mut self)->Result<Work,Error>{
        let now=self.clock.checked_add(1).ok_or(Error::TickOverflow)?;
        let mut w=Work::default();
        if WHEEL{
            let k=(now%SLOTS as u64)as usize;let mut words=std::mem::take(&mut self.summary[k]);
            while words!=0{
                let word=words.trailing_zeros()as usize;words&=words-1;
                // For SLOTS=8 a delay8 follow-up uses this same ring slot,
                // but only the same already-extracted node/word. Reinsert
                // into the cleared live word and next-cycle summary.
                let mut bits=std::mem::take(&mut self.phase[k][word]);
                while bits!=0{
                    let bit=bits.trailing_zeros()as usize;bits&=bits-1;let i=word*64+bit;
                    debug_assert_eq!(self.nodes[i].due,Some(now));
                    w.visited+=1;if self.nodes[i].advance(now){w.edges+=1}
                    if let Some(d)=self.nodes[i].due{self.insert(i,d);}
                }
            }
        }else{for n in &mut self.nodes{w.visited+=1;if n.advance(now){w.edges+=1;}}}
        self.clock=now;Ok(w)
    }
    pub fn invariant(&self)->bool{
        let valid=self.nodes.iter().all(|n|n.due.is_none_or(|d|d>self.clock&&d-self.clock<=u64::from(n.delay)));
        if !valid||!WHEEL{return valid}
        for k in 0..SLOTS{
            let mut sum=0u64;
            for (word,&bits)in self.phase[k].iter().enumerate(){
                let mut expected=0;
                for bit in 0..64{let i=word*64+bit;if self.nodes.get(i).is_some_and(|n|n.due.is_some_and(|d|d%SLOTS as u64==k as u64)){expected|=1u64<<bit}}
                if bits!=expected{return false}if bits!=0{sum|=1u64<<word}
            }
            if self.summary[k]!=sum{return false}
        }true
    }
}
#[cfg(test)]mod tests{
use super::*;
#[test]fn actual_relative_traces(){
    let mut a=Bank::<false>::new(&[2,4,8],100).unwrap();let mut b=Bank::<true>::new(&[2,4,8],100).unwrap();
    for (phase,length)in [(0,11),(1,11),(2,19),(3,11),(4,11),(5,11)]{
        for t in 0..length{
            if t>0{assert_eq!(a.step().unwrap().edges,b.step().unwrap().edges)}
            let change=match (phase,t){(0,0)|(2,0)|(3,0)|(4,1)=>Some(true),(1,0)|(2,1)|(4,0)|(5,0)=>Some(false),_=>None};
            if let Some(v)=change{for i in 0..3{assert_eq!(a.edit(i,v),b.edit(i,v));}}
            assert_eq!(a.nodes(),b.nodes());assert!(b.invariant());
            for (n,d)in a.nodes().iter().zip([2,4,8]){
                let expected=match phase{0|3=>t>=d,1|5=>t<d,2=>t>=d&&t<2*d,4=>true,_=>unreachable!()};
                assert_eq!(n.powered,expected);
            }
        }
    }
}
#[test]fn independent_random_oracle(){
    let delays:Vec<_>=(0..133).map(|i|[2,4,8][i%3]).collect();
    let mut a=Bank::<false>::new(&delays,0).unwrap();let mut b=Bank::<true>::new(&delays,0).unwrap();let mut wide=Bank::<true,16>::new(&delays,0).unwrap();
    // Independent explicit countdown; no absolute wheel or modulo.
    let mut input=vec![false;delays.len()];let mut out=input.clone();let mut remain=vec![0u8;delays.len()];
    let mut seed=0x99387412u32;fn r(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    for tick in 0..30000u64{
        for _ in 0..r(&mut seed)%17{let i=r(&mut seed)as usize%delays.len();let v=r(&mut seed)&1==1;
            let changed=input[i]!=v;if changed{input[i]=v;if remain[i]==0&&out[i]!=v{remain[i]=delays[i]}}
            assert_eq!(a.edit(i,v),Ok(changed));assert_eq!(b.edit(i,v),Ok(changed));assert_eq!(wide.edit(i,v),Ok(changed));
        }
        assert_eq!(a.nodes(),b.nodes());assert_eq!(a.nodes(),wide.nodes());assert!(a.invariant()&&b.invariant()&&wide.invariant());
        for i in 0..delays.len(){assert_eq!((a.nodes()[i].input,a.nodes()[i].powered,a.nodes()[i].due),(input[i],out[i],if remain[i]==0{None}else{Some(tick+u64::from(remain[i]))}));}
        let mut edges=0;
        for i in 0..remain.len(){if remain[i]>0{remain[i]-=1;if remain[i]==0{
            if !out[i]{out[i]=true;edges+=1;if !input[i]{remain[i]=delays[i]}}
            else if !input[i]{out[i]=false;edges+=1}
        }}}
        assert_eq!(a.step().unwrap().edges,edges);assert_eq!(b.step().unwrap().edges,edges);assert_eq!(wide.step().unwrap().edges,edges);
    }
}
#[test]fn overflow_and_bounds(){
    assert!(matches!(Bank::<true>::new(&[],0),Err(Error::Bounds)));assert!(matches!(Bank::<true>::new(&[3],0),Err(Error::Delay)));
    let mut a=Bank::<true>::new(&[8],u64::MAX-16).unwrap();a.edit(0,true).unwrap();a.edit(0,false).unwrap();
    for _ in 0..16{a.step().unwrap();assert!(a.invariant())}
    let n=a.nodes().to_vec();assert_eq!(a.edit(0,true),Err(Error::TickOverflow));assert_eq!(a.edit(1,true),Err(Error::Bounds));assert_eq!(a.step(),Err(Error::TickOverflow));assert_eq!(a.nodes(),n);
}
}
