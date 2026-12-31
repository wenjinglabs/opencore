// Appended only to the pinned original SWD1 candidate in a temporary
// build module; approved delta.rs/prepared.rs remain unchanged.
// Optional section-local mutable delta storage, not a hot world array.
struct MutGroup{x:i32,z:i32,cells:Vec<Local>}
pub struct MutableGrouped{
    identity:Identity,revision:u64,groups:Vec<MutGroup>,count:usize,local_bytes:usize,limits:Limits,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct GroupBacking{pub entries:usize,pub sections:usize,pub local_capacity_entries:usize,pub metadata_capacity_sections:usize,pub local_bytes:usize,pub metadata_bytes:usize,pub total_bytes:usize}
fn local_bytes(n:usize)->Result<usize,Error>{n.checked_mul(size_of::<Local>()).ok_or(Error::Budget)}
fn group_bytes(n:usize)->Result<usize,Error>{n.checked_mul(size_of::<MutGroup>()).ok_or(Error::Budget)}
fn sum_bytes(a:usize,b:usize)->Result<usize,Error>{a.checked_add(b).ok_or(Error::Budget)}
fn growth(capacity:usize,needed:usize,limit:usize)->Result<usize,Error>{
    let target=if capacity==0{1}else{capacity.saturating_mul(2)}.max(needed).min(limit);
    if target<needed{return Err(Error::Budget)}Ok(target)
}
fn parse_group_entry(b:&[u8])->Entry{
    Entry{key:Key{x:i32::from_le_bytes(b[..4].try_into().unwrap()),z:i32::from_le_bytes(b[4..8].try_into().unwrap()),cell:u16::from_le_bytes(b[8..10].try_into().unwrap())},base:b[10],value:b[11]}
}
fn local(e:Entry)->Local{Local{cell:e.key.cell,base:e.base,value:e.value}}
fn section(e:Entry)->(i32,i32){(e.key.x,e.key.z)}
impl MutableGrouped{
    pub fn new(identity:Identity,limits:Limits)->Result<Self,Error>{
        guard(identity,limits)?;
        Ok(Self{identity,revision:1,groups:Vec::new(),count:0,local_bytes:0,limits})
    }
    pub fn identity(&self)->Identity{self.identity}
    pub fn revision(&self)->u64{self.revision}
    pub fn len(&self)->usize{self.count}
    pub fn backing(&self)->usize{self.groups.capacity()*size_of::<MutGroup>()+self.local_bytes}
    pub fn memory(&self)->GroupBacking{
        let meta=self.groups.capacity()*size_of::<MutGroup>();
        GroupBacking{entries:self.count,sections:self.groups.len(),local_capacity_entries:self.local_bytes/size_of::<Local>(),
            metadata_capacity_sections:self.groups.capacity(),local_bytes:self.local_bytes,metadata_bytes:meta,total_bytes:meta+self.local_bytes}
    }
    pub fn iter_entries(&self)->impl Iterator<Item=Entry>+'_{
        self.groups.iter().flat_map(|g|g.cells.iter().map(move|e|Entry{key:Key{x:g.x,z:g.z,cell:e.cell},base:e.base,value:e.value}))
    }
    fn group(&self,key:Key)->Result<usize,usize>{self.groups.binary_search_by_key(&(key.x,key.z),|g|(g.x,g.z))}
    fn read_base(&self,key:Key,generate:&impl Fn(Identity,Key)->u8)->Result<u8,Error>{
        if !key.valid(){return Err(Error::Bounds)}
        let base=generate(self.identity,key);if !known(base){return Err(Error::Base)}Ok(base)
    }
    pub fn get(&self,key:Key,generate:&impl Fn(Identity,Key)->u8)->Result<u8,Error>{
        let base=self.read_base(key,generate)?;
        if let Ok(g)=self.group(key){
            let cells=&self.groups[g].cells;
            if let Ok(i)=cells.binary_search_by_key(&key.cell,|e|e.cell){
                if cells[i].base!=base{return Err(Error::Base)}return Ok(cells[i].value)
            }
        }Ok(base)
    }
    fn reserve_extra(&self,extra:usize)->Result<(),Error>{
        if sum_bytes(self.backing(),extra)?>self.limits.peak_backing{Err(Error::Budget)}else{Ok(())}
    }
    /// Exclusive checked preflight. Allocate/stage all required *new*
    /// backing while old metadata+all local buffers remain intact. Drop
    /// aborts. No allocation or fallible check at commit. Local buffer
    /// capacity is independently bounded by CELLS and the global entry
    /// limit; total retained backing incl slack is capped in bytes.
    pub fn prepare_edit(&mut self,expected_rev:u64,key:Key,before:u8,value:u8,generate:&impl Fn(Identity,Key)->u8)->Result<PreparedGroupedEdit<'_>,Error>{
        if self.revision!=expected_rev{return Err(Error::Stale)}
        if !known(before)||!known(value){return Err(Error::State)}
        let base=self.read_base(key,generate)?;
        let g=self.group(key);
        let at=if let Ok(g)=g{Some(self.groups[g].cells.binary_search_by_key(&key.cell,|e|e.cell))}else{None};
        let current=match (g,at){
            (Ok(g),Some(Ok(i)))=>{
                let e=self.groups[g].cells[i];if e.base!=base{return Err(Error::Base)}e.value
            },_=>base,
        };
        if current!=before{return Err(Error::Stale)}
        if current==value{return Ok(PreparedGroupedEdit{rev:self.revision,target:self,op:GroupedOp::Noop,extra:0})}
        let rev=self.revision.checked_add(1).ok_or(Error::Revision)?;
        let entry=Local{cell:key.cell,base,value};
        let (op,extra)=match (g,at){
            (Ok(g),Some(Ok(i)))=>(if value==base{GroupedOp::Remove(g,i)}else{GroupedOp::Update(g,i,value)},0),
            (Ok(g),Some(Err(i)))=>{
                if self.count>=self.limits.entries{return Err(Error::Budget)}
                let cells=&self.groups[g].cells;
                if cells.len()==cells.capacity(){
                    let lim=CELLS.min(self.limits.entries);
                    let target=growth(cells.capacity(),cells.len()+1,lim)?;
                    self.reserve_extra(local_bytes(target)?)?;
                    let mut staged=Vec::new();staged.try_reserve_exact(target).map_err(|_|Error::Allocation)?;
                    let actual=local_bytes(staged.capacity())?;
                    if staged.capacity()>lim{return Err(Error::Budget)}
                    self.reserve_extra(actual)?;
                    staged.extend_from_slice(cells);staged.insert(i,entry);
                    (GroupedOp::ReplaceLocal(g,staged),actual)
                }else{(GroupedOp::InsertLocal(g,i,entry),0)}
            },
            (Err(at),None)=>{
                if self.count>=self.limits.entries{return Err(Error::Budget)}
                let target=if self.groups.capacity()==self.groups.len(){Some(growth(self.groups.capacity(),self.groups.len()+1,self.limits.entries)?)}else{None};
                let extra=sum_bytes(local_bytes(1)?,if let Some(n)=target{group_bytes(n)?}else{0})?;
                self.reserve_extra(extra)?;
                let mut cells=Vec::new();cells.try_reserve_exact(1).map_err(|_|Error::Allocation)?;
                let local_actual=local_bytes(cells.capacity())?;
                if cells.capacity()>CELLS.min(self.limits.entries){return Err(Error::Budget)}
                // Check actual local capacity plus requested meta BEFORE
                // allocating the second vector if the allocator differs.
                self.reserve_extra(sum_bytes(local_actual,if let Some(n)=target{group_bytes(n)?}else{0})?)?;
                let stage=if let Some(n)=target{
                    let mut groups=Vec::new();groups.try_reserve_exact(n).map_err(|_|Error::Allocation)?;
                    if groups.capacity()>self.limits.entries{return Err(Error::Budget)}Some(groups)
                }else{None};
                let extra=sum_bytes(local_actual,stage.as_ref().map_or(Ok(0),|v:&Vec<MutGroup>|group_bytes(v.capacity()))?)?;
                self.reserve_extra(extra)?;
                cells.push(entry);
                (GroupedOp::InsertGroup{at,group:MutGroup{x:key.x,z:key.z,cells},stage},extra)
            },
            _=>unreachable!("section/local search invariant"),
        };
        Ok(PreparedGroupedEdit{target:self,rev,op,extra})
    }
    pub fn edit(&mut self,expected_rev:u64,key:Key,before:u8,value:u8,generate:&impl Fn(Identity,Key)->u8)->Result<bool,Error>{
        self.prepare_edit(expected_rev,key,before,value,generate).map(PreparedGroupedEdit::commit)
    }
    pub fn materialize(&self,x:i32,z:i32,generate:&impl Fn(Identity,Key)->u8)->Result<[u8;CELLS],Error>{
        let key=Key{x,z,cell:0};if !key.valid(){return Err(Error::Bounds)}
        let mut out=[0u8;CELLS];
        for (i,v)in out.iter_mut().enumerate(){
            let base=generate(self.identity,Key{cell:i as u16,..key});
            if !known(base){return Err(Error::Base)}*v=base;
        }
        if let Ok(g)=self.group(key){
            for e in &self.groups[g].cells{let i=e.cell as usize;if out[i]!=e.base{return Err(Error::Base)}out[i]=e.value;}
        }
        Ok(out)
    }
    pub fn release_empty(&mut self)->bool{
        if self.count==0{debug_assert!(self.groups.is_empty()&&self.local_bytes==0);self.groups=Vec::new();true}else{false}
    }
    /// Direct canonical SWD1 output; no temporary flat entry Vec.
    pub fn encode(&self,generate:&impl Fn(Identity,Key)->u8)->Result<Vec<u8>,Error>{
        for e in self.iter_entries(){if self.read_base(e.key,generate)?!=e.base{return Err(Error::Base)}}
        let size=HEAD+self.count*WIRE+4;self.reserve_extra(size)?;
        let mut out=Vec::new();out.try_reserve_exact(size).map_err(|_|Error::Allocation)?;self.reserve_extra(out.capacity())?;
        out.extend_from_slice(b"SWD1");out.extend_from_slice(&[1,0,0,0]);
        out.extend_from_slice(&self.identity.seed.to_le_bytes());out.extend_from_slice(&self.identity.generator);
        out.extend_from_slice(&self.identity.registry);out.extend_from_slice(&self.identity.world);
        out.extend_from_slice(&self.revision.to_le_bytes());out.extend_from_slice(&(self.count as u32).to_le_bytes());
        debug_assert_eq!(out.len(),HEAD);
        for e in self.iter_entries(){out.extend_from_slice(&e.key.x.to_le_bytes());out.extend_from_slice(&e.key.z.to_le_bytes());out.extend_from_slice(&e.key.cell.to_le_bytes());out.push(e.base);out.push(e.value);}
        out.extend_from_slice(&crc::checksum(&out).to_le_bytes());Ok(out)
    }
    /// Same existing wire/identity/validation order. Validate all input
    /// and count exact groups before allocating *any* grouped backing.
    /// Keep caller-owned input bytes charged throughout direct build.
    pub fn decode(input:&[u8],identity:Identity,limits:Limits,generate:&impl Fn(Identity,Key)->u8)->Result<Self,Error>{
        guard(identity,limits)?;
        if input.len()<HEAD+4||input.len()>HEAD+MAX_ENTRIES*WIRE+4||&input[..4]!=b"SWD1"||input[4..8]!=[1,0,0,0]{return Err(Error::Format)}
        if i32::from_le_bytes(input[8..12].try_into().unwrap())!=identity.seed||input[12..44]!=identity.generator||input[44..76]!=identity.registry||input[76..92]!=identity.world{return Err(Error::Identity)}
        let revision=u64::from_le_bytes(input[92..100].try_into().unwrap());if revision==0{return Err(Error::Revision)}
        let n=u32::from_le_bytes(input[100..104].try_into().unwrap())as usize;
        if n>limits.entries||input.len()!=HEAD+n*WIRE+4{return Err(Error::Format)}
        if crc::checksum(&input[..input.len()-4])!=u32::from_le_bytes(input[input.len()-4..].try_into().unwrap()){return Err(Error::Crc)}
        let records=&input[HEAD..input.len()-4];let mut prior:Option<Key>=None;let mut groups=0;
        for b in records.chunks_exact(WIRE){
            let e=parse_group_entry(b);
            if !e.key.valid(){return Err(Error::Bounds)}
            if !known(e.base)||!known(e.value)||e.base==e.value{return Err(Error::State)}
            if prior.is_some_and(|k|k>=e.key){return Err(Error::Order)}
            if prior.is_none_or(|k|(k.x,k.z)!=(e.key.x,e.key.z)){groups+=1}
            prior=Some(e.key);if generate(identity,e.key)!=e.base{return Err(Error::Base)}
        }
        Self::build_sorted(identity,revision,limits,n,groups,input.len(),|i|parse_group_entry(&records[i*WIRE..(i+1)*WIRE]))
    }
    /// Source Delta is already validated; no-gain/cap/allocation refusal
    /// returns original ownership with exact original bytes and revision.
    /// Conversion coexists with all flat backing until complete.
    pub fn from_flat(d:Delta)->Result<Self,(Delta,Error)>{
        let n=d.entries.len();let groups=d.entries.iter().enumerate().filter(|&(i,e)|i==0||section(*e)!=section(d.entries[i-1])).count();
        let requested=match sum_bytes(group_bytes(groups).unwrap_or(usize::MAX),local_bytes(n).unwrap_or(usize::MAX)){
            Ok(v)=>v,Err(e)=>return Err((d,e)),
        };
        if n!=0&&requested>=d.backing(){return Err((d,Error::Budget))}
        let built=Self::build_sorted(d.identity,d.revision,d.limits,n,groups,d.backing(),|i|d.entries[i]);
        match built{
            Ok(g) if n==0||g.backing()<d.backing()=>Ok(g),
            Ok(_)=>Err((d,Error::Budget)),Err(e)=>Err((d,e)),
        }
    }
    fn build_sorted(identity:Identity,revision:u64,limits:Limits,n:usize,groups:usize,source_bytes:usize,at:impl Fn(usize)->Entry)->Result<Self,Error>{
        // No caller exposure until full validated copy. Counted input/old
        // source bytes, new group metadata, and all local actual backing.
        let requested=sum_bytes(group_bytes(groups)?,local_bytes(n)?)?;
        if sum_bytes(source_bytes,requested)?>limits.peak_backing{return Err(Error::Budget)}
        let mut out=Vec::new();out.try_reserve_exact(groups).map_err(|_|Error::Allocation)?;
        if out.capacity()>limits.entries{return Err(Error::Budget)}
        let meta=group_bytes(out.capacity())?;
        if sum_bytes(source_bytes,sum_bytes(meta,local_bytes(n)?)?)?>limits.peak_backing{return Err(Error::Budget)}
        let mut local_total=0;let mut first=0;
        while first<n{
            let e=at(first);let key=section(e);let mut end=first+1;
            while end<n&&section(at(end))==key{end+=1}
            let len=end-first;if len>CELLS{return Err(Error::Bounds)}
            // Prior actual backing plus requested new local before alloc.
            if sum_bytes(source_bytes,sum_bytes(meta,sum_bytes(local_total,local_bytes(len)?)?)?)?>limits.peak_backing{return Err(Error::Budget)}
            let mut cells=Vec::new();cells.try_reserve_exact(len).map_err(|_|Error::Allocation)?;
            if cells.capacity()>CELLS.min(limits.entries){return Err(Error::Budget)}
            local_total=sum_bytes(local_total,local_bytes(cells.capacity())?)?;
            if sum_bytes(source_bytes,sum_bytes(meta,local_total)?)?>limits.peak_backing{return Err(Error::Budget)}
            for i in first..end{cells.push(local(at(i)))}
            out.push(MutGroup{x:key.0,z:key.1,cells});first=end;
        }
        debug_assert_eq!(out.len(),groups);
        Ok(Self{identity,revision,groups:out,count:n,local_bytes:local_total,limits})
    }
}
enum GroupedOp{
    Noop,Update(usize,usize,u8),Remove(usize,usize),InsertLocal(usize,usize,Local),ReplaceLocal(usize,Vec<Local>),
    InsertGroup{at:usize,group:MutGroup,stage:Option<Vec<MutGroup>>},
}
pub struct PreparedGroupedEdit<'a>{target:&'a mut MutableGrouped,rev:u64,op:GroupedOp,extra:usize}
impl PreparedGroupedEdit<'_>{
    pub fn changed(&self)->bool{!matches!(self.op,GroupedOp::Noop)}
    /// Actual additional staged logical backing coexists with old state.
    pub fn staged_backing(&self)->usize{self.extra}
    /// Caller may perform only the exact corresponding checked owner
    /// mutation under a disjoint borrow, then commit. This extension
    /// performs no actual game/disk/FFI transaction.
    pub fn commit(self)->bool{
        let changed=self.changed();let d=self.target;
        match self.op{
            GroupedOp::Noop=>{},
            GroupedOp::Update(g,i,v)=>d.groups[g].cells[i].value=v,
            GroupedOp::Remove(g,i)=>{
                if d.groups[g].cells.len()==1{
                    let old=d.groups.remove(g);d.local_bytes-=old.cells.capacity()*size_of::<Local>();
                }else{d.groups[g].cells.remove(i);}
                d.count-=1;
            },
            GroupedOp::InsertLocal(g,i,e)=>{d.groups[g].cells.insert(i,e);d.count+=1;},
            GroupedOp::ReplaceLocal(g,staged)=>{
                d.local_bytes-=d.groups[g].cells.capacity()*size_of::<Local>();
                d.local_bytes+=staged.capacity()*size_of::<Local>();
                d.groups[g].cells=staged;d.count+=1;
            },
            GroupedOp::InsertGroup{at,group,stage}=>{
                d.local_bytes+=group.cells.capacity()*size_of::<Local>();
                if let Some(mut staged)=stage{
                    // Move existing Group descriptors and Vec ownership,
                    // not their local payload arrays. Reserved metadata
                    // already fits old groups+new group; never realloc.
                    for old in std::mem::take(&mut d.groups){staged.push(old)}
                    staged.insert(at,group);d.groups=staged;
                }else{d.groups.insert(at,group)}
                d.count+=1;
            },
        }
        d.revision=self.rev;changed
    }
}
