// Original bounded synthetic u64 scheduled-event snapshot extension.
// Appended to the hash-pinned indexed heap; no MC/disk/production use.
pub const SNAP_MAX:usize=16_384;
pub const SNAP_HEADER:usize=52;
pub const SNAP_FIXED_RECORD:usize=26;
pub const SNAP_MAX_RECORD:usize=33;
pub const SNAP_MAX_WIRE:usize=SNAP_HEADER+SNAP_MAX*SNAP_MAX_RECORD+4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum SnapshotError{Identity,Limit,Length,Header,Checksum,Encoding,NonCanonical,KeyOrder,SerialRange,DuplicateSerial,PastDue,Overflow,Allocation,OwnerExhausted}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum SnapshotEncoding{Fixed,Compact,Smallest}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum WireEncoding{Fixed,Compact}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct ScopedToken{owner_id:u64,key:u64,serial:u64}
impl ScopedToken{pub fn key(self)->u64{self.key}pub fn serial(self)->u64{self.serial}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum ScopedSchedule{Inserted(ScopedToken),Duplicate(ScopedToken)}
pub struct Snapshot{bytes:Vec<u8>,encoding:WireEncoding}
impl Snapshot{pub fn bytes(&self)->&[u8]{&self.bytes}pub fn encoding(&self)->WireEncoding{self.encoding}pub fn backing_bytes(&self)->usize{self.bytes.capacity()}}
pub struct ScopedQueue{owner_id:u64,world:[u8;16],core:Indexed<u64>}
static SNAP_NEXT_OWNER:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
fn next_owner()->Result<u64,SnapshotError>{SNAP_NEXT_OWNER.fetch_update(std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed,|v|v.checked_add(1)).map_err(|_|SnapshotError::OwnerExhausted)}
fn check_identity(w:[u8;16])->Result<(),SnapshotError>{if w==[0;16]{Err(SnapshotError::Identity)}else{Ok(())}}
fn var_len(v:u64)->usize{(64-v.leading_zeros()).max(1).div_ceil(7)as usize}
fn put_var(mut v:u64,w:&mut Vec<u8>){while v>=128{w.push((v as u8&127)|128);v>>=7}w.push(v as u8)}
fn get_var(b:&[u8],p:&mut usize)->Result<u64,SnapshotError>{
    let mut v=0u64;for i in 0..10{let x=*b.get(*p).ok_or(SnapshotError::Length)?;*p+=1;let lane=x&127;
        if i==9&&x>1{return Err(SnapshotError::Overflow)}v|=u64::from(lane)<<(i*7);
        if x&128==0{if i!=0&&lane==0{return Err(SnapshotError::NonCanonical)}return Ok(v)}
    }Err(SnapshotError::Overflow)
}
fn zig(p:i16)->u64{let n=i32::from(p);((n<<1)^(n>>31))as u64}
fn unzig(v:u64)->Result<i16,SnapshotError>{if v>u64::from(u16::MAX){return Err(SnapshotError::Overflow)}Ok(((v>>1)as i32^-((v&1)as i32))as i16)}
fn u64le(b:&[u8],p:usize)->u64{u64::from_le_bytes(b[p..p+8].try_into().expect("checked fixed length"))}
fn u32le(b:&[u8],p:usize)->u32{u32::from_le_bytes(b[p..p+4].try_into().expect("checked header"))}
struct Header{world:[u8;16],now:u64,limit:usize,count:usize,next:Option<u64>,encoding:WireEncoding}
fn header(expect_world:[u8;16],b:&[u8])->Result<(Header,&[u8]),SnapshotError>{
    check_identity(expect_world)?;if b.len()<SNAP_HEADER+4||b.len()>SNAP_MAX_WIRE{return Err(SnapshotError::Length)}
    if &b[..5]!=b"STQ1\x01"||b[7]!=0{return Err(SnapshotError::Header)}
    let encoding=match b[5]{0=>WireEncoding::Fixed,1=>WireEncoding::Compact,_=>return Err(SnapshotError::Encoding)};
    let next_raw=u64le(b,40);let next=match b[6]{0=>Some(next_raw),1 if next_raw==0=>None,_=>return Err(SnapshotError::NonCanonical)};
    let world:[u8;16]=b[8..24].try_into().unwrap();if world!=expect_world{return Err(SnapshotError::Identity)}
    let now=u64le(b,24);let limit=u32le(b,32)as usize;let count=u32le(b,36)as usize;
    if limit==0||limit>SNAP_MAX||count>limit{return Err(SnapshotError::Limit)}
    let payload=u32le(b,48)as usize;let valid=match encoding{WireEncoding::Fixed=>payload==count*SNAP_FIXED_RECORD,WireEncoding::Compact=>payload>=count*4&&payload<=count*SNAP_MAX_RECORD};
    if !valid||payload!=b.len()-SNAP_HEADER-4{return Err(SnapshotError::Length)}
    let end=b.len()-4;if snapshot_crc::checksum(&b[..end])!=u32le(b,end){return Err(SnapshotError::Checksum)}
    Ok((Header{world,now,limit,count,next,encoding},&b[SNAP_HEADER..end]))
}
fn get_event(h:&Header,body:&[u8],pos:&mut usize,prev:Option<u64>)->Result<Event<u64>,SnapshotError>{
    let (key,due,priority,serial)=match h.encoding{
        WireEncoding::Fixed=>{let p=*pos;let r=body.get(p..p+SNAP_FIXED_RECORD).ok_or(SnapshotError::Length)?;*pos+=SNAP_FIXED_RECORD;
            (u64le(r,0),u64le(r,8),i16::from_le_bytes(r[16..18].try_into().unwrap()),u64le(r,18))},
        WireEncoding::Compact=>{
            let delta=get_var(body,pos)?;let key=match prev{Some(p) if delta!=0=>p.checked_add(delta).ok_or(SnapshotError::Overflow)?,Some(_)=>return Err(SnapshotError::KeyOrder),None=>delta};
            let due=h.now.checked_add(get_var(body,pos)?).ok_or(SnapshotError::Overflow)?;let priority=unzig(get_var(body,pos)?)?;let serial=get_var(body,pos)?;(key,due,priority,serial)
        }
    };
    if prev.is_some_and(|p|p>=key){return Err(SnapshotError::KeyOrder)}if due<h.now{return Err(SnapshotError::PastDue)}if h.next.is_some_and(|n|serial>=n){return Err(SnapshotError::SerialRange)}
    Ok(Event{due,priority,serial,key})
}
impl ScopedQueue{
    pub fn new(world:[u8;16],now:u64,limit:usize)->Result<Self,SnapshotError>{
        check_identity(world)?;if limit==0||limit>SNAP_MAX{return Err(SnapshotError::Limit)}let core=Indexed::new(now,limit).map_err(|_|SnapshotError::Limit)?;
        Ok(Self{world,owner_id:next_owner()?,core})
    }
    pub fn world(&self)->[u8;16]{self.world}pub fn now(&self)->u64{self.core.now}pub fn limit(&self)->usize{self.core.limit}pub fn len(&self)->usize{self.core.heap.len()}pub fn next_serial(&self)->Option<u64>{self.core.next}
    pub fn backing(&self)->Backing{self.core.backing()}pub fn metrics(&self)->Metrics{self.core.metrics()}
    fn scope(&self,t:Token<u64>)->ScopedToken{ScopedToken{owner_id:self.owner_id,key:t.key,serial:t.serial}}
    pub fn schedule(&mut self,key:u64,due:u64,priority:i16)->Result<ScopedSchedule,Error>{let r=self.core.schedule(key,due,priority)?;Ok(match r{Schedule::Inserted(t)=>ScopedSchedule::Inserted(self.scope(t)),Schedule::Duplicate(t)=>ScopedSchedule::Duplicate(self.scope(t))})}
    pub fn schedule_after(&mut self,key:u64,delay:u64,priority:i16)->Result<ScopedSchedule,Error>{let due=self.now().checked_add(delay).ok_or(Error::TickOverflow)?;self.schedule(key,due,priority)}
    /// Process-local instance token; not persisted, authentic or a
    /// capability across queues. Restored owners issue fresh scopes.
    pub fn token_for(&self,key:u64)->Option<ScopedToken>{let &id=self.core.by_key.get(&key)?;Some(self.scope(self.core.node(id).event.token()))}
    pub fn cancel(&mut self,t:ScopedToken)->bool{t.owner_id==self.owner_id&&self.core.cancel(Token{key:t.key,serial:t.serial})}
    pub fn pop_due(&mut self)->Option<Event<u64>>{self.core.pop_due()}
    pub fn advance(&mut self)->Result<u64,Error>{self.core.advance()}
    pub fn release_empty_capacity(&mut self)->bool{self.core.release_empty_capacity()}
    pub fn events_by_key(&self)->impl ExactSizeIterator<Item=Event<u64>>+'_ {self.core.by_key.values().map(|&id|self.core.node(id).event)}
    fn compact_bytes(&self)->usize{let mut last=0;let mut size=0;for e in self.events_by_key(){size+=var_len(e.key-last)+var_len(e.due-self.now())+var_len(zig(e.priority))+var_len(e.serial);last=e.key}size}
    /// Explicit wire encoding, no hot queue changes. Smallest compares
    /// exact wire sizes, tie fixed; no CPU or energy optimality claim.
    /// Returned snapshot belongs to caller; no write/durability assertion.
    pub fn snapshot(&self,mode:SnapshotEncoding)->Result<Snapshot,SnapshotError>{
        let fixed=self.len()*SNAP_FIXED_RECORD;let (encoding,size)=match mode{
            SnapshotEncoding::Fixed=>(WireEncoding::Fixed,fixed),
            SnapshotEncoding::Compact=>(WireEncoding::Compact,self.compact_bytes()),
            SnapshotEncoding::Smallest=>{let packed=self.compact_bytes();if packed<fixed{(WireEncoding::Compact,packed)}else{(WireEncoding::Fixed,fixed)}}
        };
        let total=SNAP_HEADER+size+4;let mut b=Vec::new();b.try_reserve_exact(total).map_err(|_|SnapshotError::Allocation)?;if b.capacity()>SNAP_MAX_WIRE{return Err(SnapshotError::Allocation)}
        b.extend_from_slice(b"STQ1\x01");b.push(if encoding==WireEncoding::Fixed{0}else{1});b.push(u8::from(self.core.next.is_none()));b.push(0);
        b.extend_from_slice(&self.world);b.extend_from_slice(&self.now().to_le_bytes());b.extend_from_slice(&(self.limit()as u32).to_le_bytes());b.extend_from_slice(&(self.len()as u32).to_le_bytes());b.extend_from_slice(&self.core.next.unwrap_or(0).to_le_bytes());b.extend_from_slice(&(size as u32).to_le_bytes());
        let mut last=0;for e in self.events_by_key(){match encoding{
            WireEncoding::Fixed=>{b.extend_from_slice(&e.key.to_le_bytes());b.extend_from_slice(&e.due.to_le_bytes());b.extend_from_slice(&e.priority.to_le_bytes());b.extend_from_slice(&e.serial.to_le_bytes());},
            WireEncoding::Compact=>{put_var(e.key-last,&mut b);put_var(e.due-self.now(),&mut b);put_var(zig(e.priority),&mut b);put_var(e.serial,&mut b);last=e.key;},
        }}assert_eq!(b.len(),total-4);let crc=snapshot_crc::checksum(&b);b.extend_from_slice(&crc.to_le_bytes());Ok(Snapshot{bytes:b,encoding})
    }
    /// Restore only canonical validated bytes, preserving absolute clock,
    /// insertion serials/next Option, key identity and exact event order.
    /// Fresh process owner scope; high-water slots/metrics are not semantic
    /// wire data (peak_live reset to current count). No side effects to
    /// another queue; no partial restored queue exposed on failure.
    pub fn restore(world:[u8;16],bytes:&[u8])->Result<Self,SnapshotError>{
        let(h,body)=header(world,bytes)?;let mut core=Indexed::new(h.now,h.limit).map_err(|_|SnapshotError::Limit)?;core.next=h.next;
        core.slots.try_reserve_exact(h.count).map_err(|_|SnapshotError::Allocation)?;core.heap.try_reserve_exact(h.count).map_err(|_|SnapshotError::Allocation)?;
        if core.slots.capacity()>h.limit||core.heap.capacity()>h.limit{return Err(SnapshotError::Allocation)}
        let mut pos=0;let mut prev=None;for i in 0..h.count{let e=get_event(&h,body,&mut pos,prev)?;prev=Some(e.key);let slot=i as u32;core.slots.push(Slot::Occupied(Node{event:e,position:slot}));core.heap.push(slot)}
        if pos!=body.len(){return Err(SnapshotError::Length)}
        // Reuse charged heap ID vector as serial-uniqueness scratch; no
        // duplicate serial sort buffer or tombstones. Only then build map.
        let slots=&core.slots;let serial=|id:u32|match slots[id as usize]{Slot::Occupied(ref n)=>n.event.serial,_=>unreachable!()};
        core.heap.sort_unstable_by_key(|&id|serial(id));if core.heap.windows(2).any(|x|serial(x[0])==serial(x[1])){return Err(SnapshotError::DuplicateSerial)}
        for (i,&id)in core.heap.iter().enumerate(){match &mut core.slots[id as usize]{Slot::Occupied(n)=>n.position=i as u32,_=>unreachable!()}}
        // Floyd's bottom-up heap construction with exact original order.
        for p in (0..core.heap.len()/2).rev(){core.sift_down(p)}
        for (i,s)in core.slots.iter().enumerate(){let Slot::Occupied(n)=s else{unreachable!()};assert!(core.by_key.insert(n.event.key,i as u32).is_none());}
        core.metrics.peak_live=h.count;
        Ok(Self{world:h.world,owner_id:next_owner()?,core})
    }
}
