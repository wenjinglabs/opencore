// Preserve ordinary B admission; only compaction has a dominance fast path.
pub struct BatchTopK<T:Ord+Copy>{v:Vec<T>,room:usize,th:usize,hi:Option<T>,floor:Option<T>}
impl<T:Ord+Copy> BatchTopK<T>{
pub fn new(room:usize)->Self{Self{v:Vec::new(),room,th:room.saturating_mul(2).max(32),hi:None,floor:None}}
pub fn clear(&mut self){self.v.clear();self.hi=None;self.floor=None}
pub fn scratch_bytes(&self)->usize{self.v.capacity().saturating_mul(std::mem::size_of::<T>())}
#[inline] pub fn push(&mut self,x:T){
    if self.room==0||self.hi.is_some_and(|hi|x>=hi){return}
    self.v.push(x);
    if self.v.len()>=self.th{self.compact()}
}
fn compact(&mut self){
    let k=self.room;
    if self.v.len()-k==k && self.v[k]<=self.floor.unwrap_or(self.v[0]){
        let first=self.v[k];let mut lo=first;let mut hi=first;
        for &x in &self.v[k+1..]{if x<lo{lo=x}else if x>hi{hi=x}}
        if self.floor.map_or_else(||self.v[..k].iter().all(|&x|hi<=x),|floor|hi<=floor){
            self.v.copy_within(k..,0);self.v.truncate(k);self.hi=Some(hi);self.floor=Some(lo);return
        }
    }
    let (_,last,_)=self.v.select_nth_unstable(k-1);self.hi=Some(*last);self.floor=None;self.v.truncate(k)
}
pub fn finish(&mut self)->&[T]{
    if self.v.len()>self.room{self.v.select_nth_unstable(self.room);self.v.truncate(self.room)}
    self.v.sort_unstable();
    if self.room!=0 && self.v.len()==self.room {self.hi=self.v.last().copied();self.floor=self.v.first().copied()}
    &self.v
}
}
