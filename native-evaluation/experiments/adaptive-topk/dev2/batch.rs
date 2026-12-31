// Exact bounded top-k for fully ordered, Copy scheduling keys. No input-sized reserve.
pub struct BatchTopK<T: Ord + Copy> {
    room: usize, kept: Vec<T>, next: Vec<T>, bounds: Option<(T,T)>,
}
impl<T: Ord + Copy> BatchTopK<T> {
    pub fn new(room: usize) -> Self { Self {room, kept: Vec::new(), next: Vec::new(), bounds: None} }
    pub fn clear(&mut self) { self.kept.clear(); self.next.clear(); self.bounds=None; }
    pub fn scratch_bytes(&self) -> usize { (self.kept.capacity().saturating_add(self.next.capacity())).saturating_mul(std::mem::size_of::<T>()) }
    #[inline]
    pub fn push(&mut self, x:T) {
        if self.room==0 {return}
        if let Some((_,hi))=self.bounds {
            if x>=hi {return}
            if self.room==1 { self.kept[0]=x; self.bounds=Some((x,x)); return }
            self.next.push(x);
            if self.next.len()==self.room { self.flush(); }
        } else {
            self.kept.push(x);
            if self.kept.len()==self.room { self.bounds=Some(Self::minmax(&self.kept)); }
        }
    }
    fn minmax(xs: &[T]) -> (T,T) {
        let mut lo=xs[0]; let mut hi=lo;
        for &x in &xs[1..] { if x < lo {lo=x} else if x > hi {hi=x} }
        (lo,hi)
    }
    fn flush(&mut self) {
        let old_lo=self.bounds.unwrap().0;
        if self.next.len()==self.room && self.next[0]<=old_lo {
            let (lo,hi)=Self::minmax(&self.next);
            if hi<=old_lo { std::mem::swap(&mut self.next,&mut self.kept); self.next.clear(); self.bounds=Some((lo,hi)); return }
        }
        self.kept.append(&mut self.next);
        let (_,tail,_)=self.kept.select_nth_unstable(self.room-1); let hi=*tail;
        self.kept.truncate(self.room);
        self.bounds=Some((*self.kept.iter().min().unwrap(),hi));
    }
    pub fn finish(&mut self) -> &[T] { if !self.next.is_empty() { self.flush(); } self.kept.sort_unstable(); &self.kept }
}
