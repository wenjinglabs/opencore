// SPDX-License-Identifier: Apache-2.0
//! Original narrow isolated side-lock component. Reject unobserved pending
//! overlaps instead of guessing Minecraft update ordering.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Bounds,Delay,Overlap,TickOverflow}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Line{delay:u8,pub input:bool,pub powered:bool,pub due:Option<u64>}
impl Line{
    fn new(delay:u8)->Self{Self{delay,input:false,powered:false,due:None}}
    fn edit(&mut self,now:u64,v:bool)->Result<bool,Error>{
        if v==self.input{return Ok(false)}
        let due=if self.due.is_none()&&v!=self.powered{
            now.checked_add(2*u64::from(self.delay)).ok_or(Error::TickOverflow)?;
            Some(now+u64::from(self.delay))
        }else{self.due};
        self.input=v;self.due=due;Ok(true)
    }
    fn edge(&mut self,now:u64)->bool{
        if self.due!=Some(now){return false}self.due=None;
        if self.powered{if self.input{return false}self.powered=false;true}
        else{self.powered=true;if !self.input{self.due=Some(now+u64::from(self.delay))}true}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Circuit{pub main:Line,pub side:Line,pub desired_main:bool}
impl Circuit{fn new(delay:u8)->Self{Self{main:Line::new(delay),side:Line::new(2),desired_main:false}}pub fn locked(&self)->bool{self.side.powered}}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]pub struct Work{pub side_visits:u32,pub main_visits:u32,pub side_edges:u32,pub main_edges:u32}
struct Wheel{slots:[Vec<u64>;8],summary:[u64;8]}
impl Wheel{
    fn new(n:usize)->Self{Self{slots:std::array::from_fn(|_|vec![0;n]),summary:[0;8]}}
    fn insert(&mut self,i:usize,d:u64){let k=(d%8)as usize;let word=i/64;let bit=1u64<<(i%64);debug_assert_eq!(self.slots[k][word]&bit,0);self.slots[k][word]|=bit;self.summary[k]|=1u64<<word}
    fn take(&mut self,k:usize)->([u64;64],u64){
        let mut out=[0;64];let mask=std::mem::take(&mut self.summary[k]);let mut words=mask;
        while words!=0{let w=words.trailing_zeros()as usize;words&=words-1;out[w]=std::mem::take(&mut self.slots[k][w]);}(out,mask)
    }
    fn bytes(&self)->usize{self.slots.iter().map(|v|v.capacity()*8).sum()}
}
fn each(bits:&[u64],mut mask:u64,mut f:impl FnMut(usize)){while mask!=0{let w=mask.trailing_zeros()as usize;mask&=mask-1;let mut b=bits[w];while b!=0{let bit=b.trailing_zeros()as usize;b&=b-1;f(w*64+bit)}}}
pub struct Bank<const ACTIVE:bool>{cells:Vec<Circuit>,now:u64,side:Wheel,main:Wheel}
impl<const ACTIVE:bool> Bank<ACTIVE>{
    pub fn new(delays:&[u8],now:u64)->Result<Self,Error>{
        if !(1..=4096).contains(&delays.len()){return Err(Error::Bounds)}if delays.iter().any(|d|![2,4,8].contains(d)){return Err(Error::Delay)}
        let words=if ACTIVE{(delays.len()+63)/64}else{0};
        Ok(Self{cells:delays.iter().copied().map(Circuit::new).collect(),now,side:Wheel::new(words),main:Wheel::new(words)})
    }
    pub fn now(&self)->u64{self.now}pub fn cells(&self)->&[Circuit]{&self.cells}
    pub fn bytes(&self)->usize{self.cells.capacity()*size_of::<Circuit>()+self.side.bytes()+self.main.bytes()}
    pub fn edit_main(&mut self,i:usize,value:bool)->Result<bool,Error>{
        let c=self.cells.get_mut(i).ok_or(Error::Bounds)?;
        if value==c.desired_main{return Ok(false)}
        if c.locked(){c.desired_main=value;return Ok(true)}
        // Pending side rise plus new main update is outside the actual
        // controlled reference. Fail closed before mutation.
        if c.side.due.is_some()&&!c.side.powered{return Err(Error::Overlap)}
        let old=c.main.due;let r=c.main.edit(self.now,value)?;c.desired_main=value;
        if ACTIVE&&old.is_none(){if let Some(d)=c.main.due{self.main.insert(i,d)}}
        Ok(r)
    }
    pub fn edit_side(&mut self,i:usize,value:bool)->Result<bool,Error>{
        let c=self.cells.get_mut(i).ok_or(Error::Bounds)?;
        if value!=c.side.input&&value&&!c.side.powered&&c.main.due.is_some(){return Err(Error::Overlap)}
        let old=c.side.due;let r=c.side.edit(self.now,value)?;
        if ACTIVE&&old.is_none(){if let Some(d)=c.side.due{self.side.insert(i,d)}}Ok(r)
    }
    fn preflight_side(c:&Circuit,next:u64)->Result<(),Error>{
        if c.side.due!=Some(next){return Ok(())}
        if !c.side.powered&&c.main.due.is_some(){return Err(Error::Overlap)}
        if c.side.powered&&!c.side.input&&c.desired_main!=c.main.input{
            if c.main.due.is_some(){return Err(Error::Overlap)}
            if c.desired_main!=c.main.powered{next.checked_add(2*u64::from(c.main.delay)).ok_or(Error::TickOverflow)?;}
        }Ok(())
    }
    fn side_step(&mut self,i:usize,now:u64,w:&mut Work){
        let c=&mut self.cells[i];w.side_visits+=1;
        if c.side.due!=Some(now){return}
        let locked=c.locked();
        if c.side.edge(now){w.side_edges+=1;}
        if ACTIVE{if let Some(d)=c.side.due{self.side.insert(i,d)}}
        if locked&&!c.locked(){
            c.main.edit(now,c.desired_main).expect("preflight proved scheduled unlock edge");
            if ACTIVE{if let Some(d)=c.main.due{self.main.insert(i,d)}}
        }
    }
    fn main_step(&mut self,i:usize,now:u64,w:&mut Work){
        let c=&mut self.cells[i];w.main_visits+=1;if c.main.due!=Some(now){return}
        debug_assert!(!c.locked());if c.main.edge(now){w.main_edges+=1}
        if ACTIVE{if let Some(d)=c.main.due{self.main.insert(i,d)}}
    }
    pub fn step(&mut self)->Result<Work,Error>{
        let now=self.now.checked_add(1).ok_or(Error::TickOverflow)?;let k=(now%8)as usize;let mut w=Work::default();
        if ACTIVE{
            let side_mask=self.side.summary[k];let main_mask=self.main.summary[k];
            if side_mask==0&&main_mask==0{self.now=now;return Ok(w)}
            let mut err=Ok(());each(&self.side.slots[k],side_mask,|i|if err.is_ok(){err=Self::preflight_side(&self.cells[i],now)});err?;
            // Extract both current due snapshots before side can schedule a
            // delay8 main edge into the same live slot for the next cycle.
            let(side,sm)=self.side.take(k);let(main,mm)=self.main.take(k);
            each(&side,sm,|i|self.side_step(i,now,&mut w));each(&main,mm,|i|self.main_step(i,now,&mut w));
        }else{
            for c in &self.cells{Self::preflight_side(c,now)?}
            for i in 0..self.cells.len(){self.side_step(i,now,&mut w)}
            for i in 0..self.cells.len(){self.main_step(i,now,&mut w)}
        }
        self.now=now;Ok(w)
    }
    pub fn invariant(&self)->bool{
        for c in &self.cells{
            if (c.locked()||c.side.due.is_some()&&!c.side.powered)&&c.main.due.is_some(){return false}
            if !c.locked()&&c.desired_main!=c.main.input{return false}
            for l in [&c.side,&c.main]{if l.due.is_some_and(|d|d<=self.now||d-self.now>u64::from(l.delay)){return false}}
        }
        if ACTIVE{for(wheel,side)in[(&self.side,true),(&self.main,false)]{
            for k in 0..8{let mut summary=0;
                for (w,&bits)in wheel.slots[k].iter().enumerate(){
                    let mut expected=0;for b in 0..64{if self.cells.get(w*64+b).is_some_and(|c|(if side{c.side.due}else{c.main.due}).is_some_and(|d|d%8==k as u64)){expected|=1u64<<b}}
                    if bits!=expected{return false}if bits!=0{summary|=1u64<<w}
                }if wheel.summary[k]!=summary{return false}
            }
        }}true
    }
}
#[cfg(test)]mod tests{
use super::*;
#[test]fn actual_six_phase_traces(){
    let mut b=Bank::<true>::new(&[2,4,8],100).unwrap();
    for (phase,length)in[(0,7),(1,11),(2,13),(3,7),(4,11),(5,13)]{
        for t in 0..length{
            if t>0{b.step().unwrap();}
            if t==0{for i in 0..3{match phase{0|3=>b.edit_side(i,true),1=>b.edit_main(i,true),2|5=>b.edit_side(i,false),4=>b.edit_main(i,false),_=>unreachable!()}.unwrap();}}
            for (c,d)in b.cells().iter().zip([2,4,8]){
                let locked=match phase{0|3=>t>=2,1|4=>true,2|5=>t<2,_=>unreachable!()};
                let powered=match phase{0|1=>false,2=>t>=2+d,3|4=>true,5=>t<2+d,_=>unreachable!()};
                assert_eq!((c.locked(),c.main.powered,c.side.powered),(locked,powered,locked));
            }assert!(b.invariant());
        }
    }
}
#[test]fn exact_randomized_scan_wheel_and_refusals(){
    let d:Vec<_>=(0..137).map(|i|[2,4,8][i%3]).collect();let mut a=Bank::<false>::new(&d,0).unwrap();let mut b=Bank::<true>::new(&d,0).unwrap();
    let mut r=0x7541u32;fn rnd(x:&mut u32)->u32{*x^=*x<<13;*x^=*x>>17;*x^=*x<<5;*x}
    for t in 0..30000{
        for _ in 0..rnd(&mut r)%17{let i=rnd(&mut r)as usize%137;let value=rnd(&mut r)&1==1;let side=rnd(&mut r)&1==1;
            let prior=b.cells().to_vec();let(x,y)=if side{(a.edit_side(i,value),b.edit_side(i,value))}else{(a.edit_main(i,value),b.edit_main(i,value))};
            assert_eq!(x,y);if y.is_err(){assert_eq!(prior,b.cells())}
        }
        assert_eq!(a.cells(),b.cells());assert!(a.invariant()&&b.invariant());assert_eq!(a.now(),t);
        let x=a.step().unwrap();let y=b.step().unwrap();assert_eq!((x.side_edges,x.main_edges),(y.side_edges,y.main_edges));
    }
}
#[test]fn overlap_and_overflow_atomic(){
    let mut b=Bank::<true>::new(&[8],0).unwrap();b.edit_main(0,true).unwrap();let old=b.cells().to_vec();assert_eq!(b.edit_side(0,true),Err(Error::Overlap));assert_eq!(b.cells(),old);
    let mut b=Bank::<true>::new(&[8],0).unwrap();b.edit_side(0,true).unwrap();let old=b.cells().to_vec();assert_eq!(b.edit_main(0,true),Err(Error::Overlap));assert_eq!(b.cells(),old);
    let mut b=Bank::<true>::new(&[8],u64::MAX-4).unwrap();b.edit_side(0,true).unwrap();b.step().unwrap();b.step().unwrap();b.edit_main(0,true).unwrap();assert_eq!(b.edit_side(0,false),Err(Error::TickOverflow));assert!(b.invariant());
    let mut a=Bank::<false>::new(&[8],u64::MAX-10).unwrap();let mut b=Bank::<true>::new(&[8],u64::MAX-10).unwrap();
    for _ in 0..1{a.edit_side(0,true).unwrap();b.edit_side(0,true).unwrap();}for _ in 0..2{a.step().unwrap();b.step().unwrap();}
    a.edit_main(0,true).unwrap();b.edit_main(0,true).unwrap();a.edit_side(0,false).unwrap();b.edit_side(0,false).unwrap();a.step().unwrap();b.step().unwrap();
    let old=b.cells().to_vec();let tick=b.now();assert_eq!(a.step(),Err(Error::TickOverflow));assert_eq!(b.step(),Err(Error::TickOverflow));assert_eq!(b.cells(),old);assert_eq!(b.now(),tick);assert!(b.invariant());
}
}
