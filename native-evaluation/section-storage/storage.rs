// SPDX-License-Identifier: Apache-2.0
//! Independent storage experiment. Numeric StateId is opaque: no block semantics,
//! normalization or narrowing. All arrays describe one 16³ section in XYZ-grid
//! order x-fastest, z-next, y-last. Never serializes process-local palette IDs.
pub type StateId = u32;
pub const CELLS:usize=16*16*16;
pub const MAX_PALETTE:usize=64;
const DEMOTE_LIVE_LIMIT:usize=16;

#[derive(Clone,Copy,Debug,Default)]
struct Entry { id:StateId, uses:u16 }
const _:()=assert!(size_of::<Entry>()==8);

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Mode { Uniform, Packed(u8), Dense }
#[derive(Debug)]
struct Packed { bits:u8, palette:Vec<Entry>, words:Vec<u64> }
impl Packed {
    fn width(n:usize)->u8{
        match n {0..=2=>1,3..=4=>2,5..=16=>4,_=>8}
    }
    fn slots(bits:u8)->usize { (1usize<<bits).min(MAX_PALETTE) }
    fn new(entries:&[Entry])->Self{
        let bits=Self::width(entries.len());
        let mut palette=Vec::with_capacity(Self::slots(bits));
        palette.extend_from_slice(entries);
        Self{bits,palette,words:vec![0;CELLS*bits as usize/64]}
    }
    #[inline] fn index(&self,i:usize)->usize{
        let bit=i*self.bits as usize;
        ((self.words[bit>>6]>>(bit&63))&((1u64<<self.bits)-1))as usize
    }
    #[inline] fn write(&mut self,i:usize,index:usize){
        let bit=i*self.bits as usize;
        let shift=bit&63;
        let mask=((1u64<<self.bits)-1)<<shift;
        self.words[bit>>6]=(self.words[bit>>6]&!mask)|((index as u64)<<shift);
    }
    fn heap(&self)->usize{
        self.palette.capacity()*size_of::<Entry>()+self.words.capacity()*8
    }
    fn decode(&self,out:&mut [StateId;CELLS]){
        let per=64/self.bits as usize;
        let mask=(1u64<<self.bits)-1;
        // Most sparse/cold sections have one very common value. Materialize it
        // once, then visit only different packed lanes. Counts originate in
        // exact mutations, so this never changes semantic content.
        if let Some((idx,entry))=self.palette.iter().enumerate().find(|(_,e)|e.uses as usize>=CELLS*7/8){
            let repeated=(u64::MAX/mask)*(idx as u64);
            out.fill(entry.id);
            for (w,&word) in self.words.iter().enumerate(){
                let mut changed=word^repeated;
                while changed!=0{
                    let lane=(changed.trailing_zeros() as usize)/self.bits as usize;
                    let shift=lane*self.bits as usize;
                    out[w*per+lane]=self.palette[((word>>shift)&mask) as usize].id;
                    changed&=!(mask<<shift);
                }
            }
            return
        }
        for (&word,chunk) in self.words.iter().zip(out.chunks_exact_mut(per)){
            let mut word=word;
            for slot in chunk{
                *slot=self.palette[(word&mask)as usize].id;
                word>>=self.bits;
            }
        }
    }
}
enum Storage { Uniform(StateId), Packed(Packed), Dense(Box<[StateId;CELLS]>) }
impl Storage {
    fn heap(&self)->usize{
        match self {Self::Uniform(_)=>0,Self::Packed(p)=>p.heap(),Self::Dense(_)=>CELLS*size_of::<StateId>()}
    }
    fn copy_into(&self,out:&mut [StateId;CELLS]){
        match self {Self::Uniform(x)=>out.fill(*x),Self::Packed(p)=>p.decode(out),Self::Dense(c)=>out.copy_from_slice(c.as_slice())}
    }
}
pub struct Section {
    data:Storage,
    // Observed exact sum of live owned backing allocations during transitions
    // (not allocator bookkeeping, stack, object size, RSS or physical pages).
    peak:usize,
    transitions:u64,
}
impl Section {
    pub fn uniform(id:StateId)->Self{Self{data:Storage::Uniform(id),peak:0,transitions:0}}
    pub fn from_cells(cells:&[StateId;CELLS])->Self{
        let data=classify(cells,MAX_PALETTE).unwrap_or_else(||Storage::Dense(Box::new(*cells)));
        let peak=data.heap();Self{data,peak,transitions:0}
    }
    pub fn mode(&self)->Mode{
        match &self.data{Storage::Uniform(_)=>Mode::Uniform,Storage::Packed(p)=>Mode::Packed(p.bits),Storage::Dense(_)=>Mode::Dense}
    }
    pub fn resident_bytes(&self)->usize {self.data.heap()}
    pub fn promotion_peak_bytes(&self)->usize {self.peak}
    pub fn transitions(&self)->u64{self.transitions}
    #[inline] pub fn get(&self,i:usize)->Option<StateId>{
        if i>=CELLS{return None}
        Some(match &self.data{
            Storage::Uniform(x)=>*x,Storage::Packed(p)=>p.palette[p.index(i)].id,Storage::Dense(d)=>d[i]
        })
    }
    pub fn get_xyz(&self,x:usize,y:usize,z:usize)->Option<StateId>{
        if x>=16||y>=16||z>=16{return None}self.get(x+16*z+256*y)
    }
    pub fn copy_into(&self,out:&mut [StateId;CELLS]){self.data.copy_into(out)}
    /// After an explicit hot-mode pin, callers can obtain one dense borrow and
    /// process a whole hot batch without per-element representation dispatch.
    /// The borrow prevents storage transitions until it ends. This object
    /// has no gameplay dirty/revision hooks; integration must own them.
    pub fn dense_cells_mut(&mut self)->Option<&mut [StateId;CELLS]>{
        if let Storage::Dense(d)=&mut self.data{Some(d.as_mut())}else{None}
    }
    fn replace_data(&mut self,next:Storage){
        let simultaneous=self.data.heap()+next.heap();
        self.peak=self.peak.max(simultaneous);
        self.transitions=self.transitions.saturating_add(1);
        self.data=next;
    }
    /// Explicit measurement-selected mode for a hot working set. It preserves
    /// every state. No heuristic silently changes IDs or mutates the world.
    pub fn pin_hot_dense(&mut self)->bool{
        if matches!(self.data,Storage::Dense(_)){return false}
        let mut cells=Box::new([0;CELLS]);self.data.copy_into(&mut cells);
        self.replace_data(Storage::Dense(cells));true
    }
    /// Cold-boundary-only demotion. Hysteresis: dense promotes on 65th live
    /// state, demotes only at ≤16 live states; require ≥25% resident capacity
    /// saving. No repeated scans/repacking on regular edits.
    pub fn compact_when_cold(&mut self)->bool{
        if matches!(self.data,Storage::Uniform(_)){return false}
        // Fixed 16 KiB stack scratch; it is not resident backing and is reported
        // separately by the benchmark (the source and candidate coexist).
        let mut cells=[0;CELLS];self.copy_into(&mut cells);
        let Some(plan)=plan(&cells,DEMOTE_LIVE_LIMIT) else{return false};
        let estimate=plan.estimated_heap();
        if estimate*4>self.resident_bytes()*3{return false}
        let next=plan.allocate(&cells);
        self.peak=self.peak.max(self.resident_bytes()+next.heap());
        if next.heap()*4>self.resident_bytes()*3{return false}
        self.replace_data(next);true
    }
    /// True iff valid and actually changed. Reuses extinct palette slots; only
    /// one-bit→two-bit→four-bit→eight-bit widening allocates new words.
    /// No allocating path for ordinary dense mutation.
    #[inline] pub fn set(&mut self,i:usize,id:StateId)->bool{
        if i>=CELLS{return false}
        match &mut self.data{
            Storage::Dense(cells)=>{if cells[i]==id{return false}cells[i]=id;true}
            Storage::Uniform(old)=>{
                if *old==id{return false}
                let mut p=Packed::new(&[Entry{id:*old,uses:(CELLS-1) as u16},Entry{id,uses:1}]);
                p.write(i,1);self.replace_data(Storage::Packed(p));true
            }
            Storage::Packed(p)=>{
                let old=p.index(i);
                if p.palette[old].id==id{return false}
                // Existing state (including an extinct state with same identity).
                if let Some(new)=p.palette.iter().position(|e|e.id==id){
                    p.palette[old].uses-=1;p.palette[new].uses+=1;p.write(i,new);return true
                }
                // A replaced last occurrence can reuse its own slot with no word write.
                if p.palette[old].uses==1{p.palette[old].id=id;return true}
                if let Some(new)=p.palette.iter().position(|e|e.uses==0){
                    p.palette[old].uses-=1;p.palette[new]=Entry{id,uses:1};p.write(i,new);return true
                }
                let new=p.palette.len();
                if new==MAX_PALETTE{
                    // Every slot live: this edit requires a 65th distinct ID.
                    let mut cells=Box::new([0;CELLS]);p.decode(&mut cells);cells[i]=id;
                    self.replace_data(Storage::Dense(cells));return true
                }
                if new==Packed::slots(p.bits){
                    // Explicitly allocate new representation; old/new backing
                    // both live until replacement, so peak accounting is exact.
                    let bits=Packed::width(new+1);
                    let mut palette=Vec::with_capacity(Packed::slots(bits));
                    palette.extend_from_slice(&p.palette);
                    palette[old].uses-=1;palette.push(Entry{id,uses:1});
                    let mut q=Packed{bits,palette,words:vec![0;CELLS*bits as usize/64]};
                    for at in 0..CELLS{q.write(at,if at==i{new}else{p.index(at)})}
                    self.replace_data(Storage::Packed(q));return true
                }
                p.palette[old].uses-=1;p.palette.push(Entry{id,uses:1});p.write(i,new);true
            }
        }
    }
}

struct Plan { entries:[Entry;MAX_PALETTE], len:usize }
fn plan(cells:&[StateId;CELLS],limit:usize)->Option<Plan>{
    let mut p=Plan{entries:[Entry::default();MAX_PALETTE],len:0};
    for &id in cells{
        if let Some(i)=p.entries[..p.len].iter().position(|e|e.id==id){p.entries[i].uses+=1}
        else{
            if p.len>=limit{return None}
            p.entries[p.len]=Entry{id,uses:1};p.len+=1
        }
    }
    Some(p)
}
impl Plan {
    fn estimated_heap(&self)->usize{
        if self.len==1{0}else{
            let bits=Packed::width(self.len);
            Packed::slots(bits)*size_of::<Entry>()+CELLS*bits as usize/8
        }
    }
    fn allocate(&self,cells:&[StateId;CELLS])->Storage{
        if self.len==1{return Storage::Uniform(self.entries[0].id)}
        let mut packed=Packed::new(&self.entries[..self.len]);
        for (i,&id) in cells.iter().enumerate(){
            let slot=self.entries[..self.len].iter().position(|e|e.id==id).unwrap();
            packed.write(i,slot);
        }
        Storage::Packed(packed)
    }
}
fn classify(cells:&[StateId;CELLS],limit:usize)->Option<Storage>{plan(cells,limit).map(|p|p.allocate(cells))}

/// Equal semantic width baseline. No byte-ID narrowing; all u32 values legal.
pub struct DenseBaseline{cells:Box<[StateId;CELLS]>}
impl DenseBaseline{
    pub fn from_cells(cells:&[StateId;CELLS])->Self{Self{cells:Box::new(*cells)}}
    #[inline] pub fn get(&self,i:usize)->Option<StateId>{self.cells.get(i).copied()}
    #[inline] pub fn set(&mut self,i:usize,id:StateId)->bool{
        let Some(p)=self.cells.get_mut(i)else{return false};if *p==id{return false}*p=id;true
    }
    pub fn copy_into(&self,out:&mut [StateId;CELLS]){out.copy_from_slice(self.cells.as_slice())}
    pub fn resident_bytes(&self)->usize{CELLS*size_of::<StateId>()}
}
