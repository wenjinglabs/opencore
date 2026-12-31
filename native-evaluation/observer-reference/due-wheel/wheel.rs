//! Isolated four-phase due wheel for the approved narrow observer model.
//! No general neighbor/redstone scheduling, coupling, tick skipping or APK.
#[allow(dead_code)]#[path="../observer.rs"]pub mod observer;
pub use observer::{Node,Error,Work};
const PHASES:usize=4;
/// Exactly one pending bit across the four phases for each node whose
/// absolute due exists (always current clock+1 or +2 in this model).
/// Counters allow a proven empty due phase to advance in O(1). Each
/// phase also summarizes nonempty 64-node words in one u64 (not actual
/// pending-node bits); sparse steps need not scan unused words.
/// FULL_WORD optionally uses sequential processing for all-64-due words.
pub struct DueWheel<const FULL_WORD:bool>{nodes:Vec<Node>,bits:[Vec<u64>;PHASES],counts:[u32;PHASES],words:[u64;PHASES],clock:u64}
#[inline]fn phase(t:u64)->usize{(t&3)as usize}
impl<const F:bool> DueWheel<F>{
    pub fn new(count:usize,clock:u64)->Result<Self,Error>{
        if !(1..=4096).contains(&count){return Err(Error::Bounds)}
        Ok(Self{nodes:vec![Node::default();count],bits:std::array::from_fn(|_|vec![0;count.div_ceil(64)]),counts:[0;PHASES],words:[0;PHASES],clock})
    }
    pub fn nodes(&self)->&[Node]{&self.nodes}
    pub fn clock(&self)->u64{self.clock}
    pub fn bytes(&self)->usize{self.nodes.capacity()*size_of::<Node>()+self.bits.iter().map(|b|b.capacity()*size_of::<u64>()).sum::<usize>()}
    pub fn pending_counts(&self)->[u32;PHASES]{self.counts}
    pub fn edit(&mut self,i:usize,value:bool)->Result<bool,Error>{
        let n=self.nodes.get_mut(i).ok_or(Error::Bounds)?;
        let was=n.due.is_some();
        // Exactly the approved model: idle mutation reserves BOTH future
        // edges before changing watched. Pending/powered edit only watched;
        // same value no-op; error leaves node and buckets unchanged.
        let changed=n.edit(self.clock,value)?;
        if !was{
            if let Some(due)=n.due{
                let p=phase(due);let bit=1u64<<(i%64);let group=i/64;
                let prior=self.bits[p][group];
                debug_assert_eq!(prior&bit,0);
                if prior==0{self.words[p]|=1u64<<group;}
                self.bits[p][group]=prior|bit;self.counts[p]+=1;
            }
        }
        Ok(changed)
    }
    /// Normal authoritative next tick. No trace allocation or callback.
    pub fn step(&mut self)->Result<Work,Error>{self.step_inner::<false>(&mut [])}
    /// Optional bounded diagnostic trace: ascending exact due node indices.
    /// Capacity is preflighted before any tick/edge mutation. Unused suffix
    /// left unchanged. No external callback side effects or allocation.
    pub fn step_ordered(&mut self,out:&mut[u16])->Result<Work,Error>{self.step_inner::<true>(out)}
    #[inline]fn step_inner<const TRACE:bool>(&mut self,out:&mut[u16])->Result<Work,Error>{
        let now=self.clock.checked_add(1).ok_or(Error::TickOverflow)?;
        let p=phase(now);let next=(p+2)&3;let expected=self.counts[p];
        if TRACE&&out.len()<(expected as usize){return Err(Error::Bounds)}
        if expected==0{self.clock=now;return Ok(Work::default())}
        // On edge is guaranteed to have space for +2 because idle edits
        // reserved through +4. Off edge at u64::MAX is valid and doesn't
        // consume next_due. No wheel arithmetic based on unchecked time.
        let next_due=now.checked_add(2);
        self.counts[p]=0;
        let mut words=std::mem::take(&mut self.words[p]);
        let mut w=Work::default();let mut moved=0u32;
        // Exact word mask visits nonempty groups in ascending order.
        // At most 64 groups because bank <=4096. No scan of empty words.
        while words!=0{
            let group=words.trailing_zeros()as usize;words&=words-1;
            let mut bits=std::mem::take(&mut self.bits[p][group]);
            debug_assert_ne!(bits,0);
            let mut requeue=0u64;
            if F&&bits==u64::MAX{
                // Full group is necessarily inside node bounds; final
                // partial group cannot have padding bits by invariant.
                for (bit,n)in self.nodes[group*64..group*64+64].iter_mut().enumerate(){
                    let i=group*64+bit;
                    let on=Self::edge(n,now,next_due);
                    requeue|=u64::from(on)<<bit;
                    if TRACE{out[w.edges as usize]=i as u16}
                    w.edges+=1;
                }
            }else{
                while bits!=0{
                    let bit=bits.trailing_zeros()as usize;bits&=bits-1;let i=group*64+bit;
                    let on=Self::edge(&mut self.nodes[i],now,next_due);
                    requeue|=u64::from(on)<<bit;
                    if TRACE{out[w.edges as usize]=i as u16}
                    w.edges+=1;
                }
            }
            if requeue!=0{
                debug_assert_eq!(self.bits[next][group]&requeue,0);
                self.bits[next][group]|=requeue;self.words[next]|=1u64<<group;moved+=requeue.count_ones();
            }
        }
        debug_assert_eq!(w.edges,expected);
        self.counts[next]+=moved;self.clock=now;w.visited=w.edges;Ok(w)
    }
    /// Exact local edge transition corresponding to root Node::advance on
    /// the due tick only. A due word is an index, never replacement time.
    #[inline]fn edge(n:&mut Node,now:u64,next_due:Option<u64>)->bool{
        debug_assert_eq!(n.due,Some(now));
        if n.powered{n.powered=false;n.due=None;false}
        else{n.powered=true;n.due=Some(next_due.expect("idle edit reserved off edge"));true}
    }
    pub fn invariant(&self)->bool{
        for p in 0..PHASES{
            if self.bits[p].iter().map(|x|x.count_ones()).sum::<u32>()!=self.counts[p]{return false}
            let words=self.bits[p].iter().enumerate().fold(0u64,|mask,(i,&b)|mask|(u64::from(b!=0)<<i));
            if words!=self.words[p]{return false}
            let tail=self.nodes.len()%64;
            if tail!=0&&self.bits[p].last().is_some_and(|v|*v>>tail!=0){return false}
        }
        self.nodes.iter().enumerate().all(|(i,n)|{
            if n.powered&&n.due.is_none(){return false}
            if n.due.is_some_and(|t|t<=self.clock||t-self.clock>2){return false}
            (0..PHASES).all(|p|{
                let has=self.bits[p][i/64]&(1u64<<(i%64))!=0;
                has==n.due.is_some_and(|t|phase(t)==p)
            })
        })
    }
}
#[cfg(test)]#[path="tests.rs"]mod tests;
