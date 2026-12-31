// Exact ordered top-k. Adjacent k-slot lanes permit O(1) block rotation with no extra scratch.
pub struct BatchTopK<T: Ord + Copy> {
    room: usize, raw: Vec<T>, kept: usize, pending: usize, bounds: Option<(T,T)>,
}
impl<T: Ord + Copy> BatchTopK<T> {
    pub fn new(room: usize) -> Self { Self {room, raw:Vec::new(), kept:0, pending:0, bounds:None} }
    pub fn clear(&mut self) { self.raw.clear(); self.kept=0; self.pending=0; self.bounds=None; }
    pub fn scratch_bytes(&self) -> usize { self.raw.capacity().saturating_mul(std::mem::size_of::<T>()) }
    #[inline] pub fn push(&mut self, x:T) {
        let Some((_,hi))=self.bounds else {
            if self.room==0 {return}
            self.raw.push(x);
            if self.raw.len()==self.room {self.bounds=Some(Self::minmax(&self.raw))}
            return
        };
        if x>=hi {return}
        if self.room==1 {self.raw[0]=x; self.bounds=Some((x,x)); return}
        let j=(self.room-self.kept)+self.pending;
        if j<self.raw.len() {self.raw[j]=x} else {self.raw.push(x)}
        self.pending+=1;
        if self.pending==self.room {self.flush()}
    }
    fn minmax(xs:&[T])->(T,T) {
        let mut lo=xs[0]; let mut hi=lo;
        for &x in &xs[1..] {if x<lo {lo=x} else if x>hi {hi=x}}
        (lo,hi)
    }
    fn flush(&mut self) {
        let n=self.room; let fresh=n-self.kept;
        if self.pending==n && self.raw[fresh]<=self.bounds.unwrap().0 {
            let (lo,hi)=Self::minmax(&self.raw[fresh..fresh+n]);
            if hi<=self.bounds.unwrap().0 {self.kept=fresh; self.pending=0; self.bounds=Some((lo,hi));return}
        }
        if self.pending<n && self.kept!=0 {self.raw.copy_within(n..2*n,self.pending)}
        self.raw.truncate(n+self.pending);
        let (_,last,_)=self.raw.select_nth_unstable(n-1); let hi=*last;
        self.raw.truncate(n); self.kept=0; self.pending=0;
        self.bounds=Some((*self.raw.iter().min().unwrap(),hi));
    }
    pub fn finish(&mut self)->&[T] {
        if self.pending>0 {self.flush()}
        let end=if self.bounds.is_some(){self.kept+self.room}else{self.raw.len()};
        let out=&mut self.raw[self.kept..end]; out.sort_unstable(); out
    }
}
