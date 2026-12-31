// Optional explicitly selected cold-boundary representation. Appended
// only to pinned flat+mutable-group source in a generated study module.
// No automatic edit switch, disk I/O or actual gameplay integration.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Representation{Flat,Grouped}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub struct BoundaryPolicy{
    pub enter_group_min_avg:usize,pub exit_to_flat_max_avg:usize,pub min_saving_percent:u8,
}
impl Default for BoundaryPolicy{
    fn default()->Self{Self{enter_group_min_avg:8,exit_to_flat_max_avg:4,min_saving_percent:25}}
}
impl BoundaryPolicy{
    fn valid(self)->bool{
        (1..=CELLS).contains(&self.enter_group_min_avg)&&self.exit_to_flat_max_avg<self.enter_group_min_avg&&
        (1..=99).contains(&self.min_saving_percent)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BoundaryReason{Switched,DensityGate,NoGain,InvalidPolicy,Refused(Error)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BoundaryReport{
    pub before:Representation,pub after:Representation,pub reason:BoundaryReason,
    pub entries:usize,pub sections:usize,pub old_backing:usize,pub new_backing:usize,
    pub target_estimate:Option<usize>,pub required_peak_estimate:Option<usize>,
    /// Caller declares separately retained logical backing (e.g. held
    /// checked wire capacity). Selector cannot attest external objects.
    pub caller_reserved:usize,
    /// Exact logical old+new+caller bytes on successful conversion;
    /// no new allocation in policy gate; refused staging may allocate
    /// then drop but old authority/backing unchanged.
    pub actual_conversion_peak:Option<usize>,
}
pub enum AdaptiveDelta{Flat(Delta),Grouped(MutableGrouped)}
pub enum AdaptivePrepared<'a>{Flat(PreparedEdit<'a>),Grouped(PreparedGroupedEdit<'a>)}
impl AdaptivePrepared<'_>{
    pub fn changed(&self)->bool{match self{Self::Flat(p)=>p.changed(),Self::Grouped(p)=>p.changed()}}
    pub fn commit(self)->bool{match self{Self::Flat(p)=>p.commit(),Self::Grouped(p)=>p.commit()}}
}
impl AdaptiveDelta{
    pub fn new_flat(identity:Identity,limits:Limits)->Result<Self,Error>{Ok(Self::Flat(Delta::new(identity,limits)?))}
    pub fn representation(&self)->Representation{match self{Self::Flat(_)=>Representation::Flat,Self::Grouped(_)=>Representation::Grouped}}
    pub fn identity(&self)->Identity{match self{Self::Flat(d)=>d.identity(),Self::Grouped(g)=>g.identity()}}
    pub fn revision(&self)->u64{match self{Self::Flat(d)=>d.revision(),Self::Grouped(g)=>g.revision()}}
    pub fn len(&self)->usize{match self{Self::Flat(d)=>d.entries.len(),Self::Grouped(g)=>g.len()}}
    pub fn backing(&self)->usize{match self{Self::Flat(d)=>d.backing(),Self::Grouped(g)=>g.backing()}}
    pub fn sections(&self)->usize{
        match self{
            Self::Flat(d)=>d.entries.iter().enumerate().filter(|&(i,e)|i==0||section(*e)!=section(d.entries[i-1])).count(),
            Self::Grouped(g)=>g.groups.len(),
        }
    }
    fn limits(&self)->Limits{match self{Self::Flat(d)=>d.limits,Self::Grouped(g)=>g.limits}}
    pub fn get(&self,key:Key,generate:&impl Fn(Identity,Key)->u8)->Result<u8,Error>{
        match self{Self::Flat(d)=>d.get(key,generate),Self::Grouped(g)=>g.get(key,generate)}
    }
    pub fn edit(&mut self,rev:u64,key:Key,before:u8,value:u8,generate:&impl Fn(Identity,Key)->u8)->Result<bool,Error>{
        match self{Self::Flat(d)=>d.edit(rev,key,before,value,generate),Self::Grouped(g)=>g.edit(rev,key,before,value,generate)}
    }
    pub fn prepare_edit(&mut self,rev:u64,key:Key,before:u8,value:u8,generate:&impl Fn(Identity,Key)->u8)->Result<AdaptivePrepared<'_>,Error>{
        match self{Self::Flat(d)=>d.prepare_edit(rev,key,before,value,generate).map(AdaptivePrepared::Flat),
            Self::Grouped(g)=>g.prepare_edit(rev,key,before,value,generate).map(AdaptivePrepared::Grouped)}
    }
    pub fn encode(&self,generate:&impl Fn(Identity,Key)->u8)->Result<Vec<u8>,Error>{
        match self{Self::Flat(d)=>d.encode(generate),Self::Grouped(g)=>g.encode(generate)}
    }
    pub fn materialize(&self,x:i32,z:i32,generate:&impl Fn(Identity,Key)->u8)->Result<[u8;CELLS],Error>{
        match self{Self::Flat(d)=>d.materialize(x,z,generate),Self::Grouped(g)=>g.materialize(x,z,generate)}
    }
    pub fn release_empty(&mut self)->bool{match self{Self::Flat(d)=>d.release_empty(),Self::Grouped(g)=>g.release_empty()}}
    /// Exact requested minimal target backing (not estimated RSS).
    fn target(&self,n:usize,groups:usize)->Result<usize,Error>{
        match self{Self::Flat(_)=>sum_bytes(group_bytes(groups)?,local_bytes(n)?),Self::Grouped(_)=>bytes(n)}
    }
    /// Explicit cold safe boundary. Consuming owner prevents any concurrent
    /// prepared mutable-borrow plan. Caller controls only this selection;
    /// subsequent edits NEVER switch automatically. No wire alloc/transform
    /// required (optional caller-held scratch is explicitly charged).
    pub fn select_at_boundary(self,policy:BoundaryPolicy,caller_reserved:usize)->(Self,BoundaryReport){
        let before=self.representation();let n=self.len();let groups=self.sections();let old=self.backing();let limits=self.limits();
        let mut report=BoundaryReport{before,after:before,reason:BoundaryReason::InvalidPolicy,entries:n,sections:groups,
            old_backing:old,new_backing:old,target_estimate:None,required_peak_estimate:None,caller_reserved,actual_conversion_peak:None};
        if !policy.valid(){return (self,report)}
        let source=match sum_bytes(old,caller_reserved){Ok(v) if v<=limits.peak_backing=>v,_=>{
            report.reason=BoundaryReason::Refused(Error::Budget);return (self,report)
        }};
        let target=match self.target(n,groups){Ok(v)=>v,Err(e)=>{report.reason=BoundaryReason::Refused(e);return(self,report)}};
        report.target_estimate=Some(target);
        let required=match sum_bytes(source,target){Ok(v)=>v,Err(e)=>{report.reason=BoundaryReason::Refused(e);return(self,report)}};
        report.required_peak_estimate=Some(required);
        // Independent density hysteresis. Never switch sparse flat only
        // because it retains capacity slack. Empty grouped may return to
        // flat if it actually releases backing, otherwise stay/no gain.
        let eligible=match before{
            Representation::Flat=>groups!=0&&n>=groups*policy.enter_group_min_avg,
            Representation::Grouped=>n<=groups*policy.exit_to_flat_max_avg,
        };
        if !eligible{report.reason=BoundaryReason::DensityGate;return(self,report)}
        let gain=|new:usize|old>new&&(new as u128)*100<=(old as u128)*(100-u128::from(policy.min_saving_percent));
        if !gain(target){report.reason=BoundaryReason::NoGain;return(self,report)}
        if required>limits.peak_backing{report.reason=BoundaryReason::Refused(Error::Budget);return(self,report)}
        match self{
            Self::Flat(d)=>{
                // Already validated sorted logical state; preserve exact
                // base/identity/revision and original ownership until all
                // staged local+metadata capacities, cap and gain verified.
                let built=MutableGrouped::build_sorted(d.identity,d.revision,d.limits,n,groups,source,|i|d.entries[i]);
                match built{
                    Ok(g)=>{
                        let new=g.backing();
                        if !gain(new){report.reason=BoundaryReason::NoGain;return(Self::Flat(d),report)}
                        let peak=match sum_bytes(source,new){Ok(v) if v<=limits.peak_backing=>v,_=>{
                            report.reason=BoundaryReason::Refused(Error::Budget);return(Self::Flat(d),report)
                        }};
                        report.after=Representation::Grouped;report.reason=BoundaryReason::Switched;report.new_backing=new;report.actual_conversion_peak=Some(peak);
                        (Self::Grouped(g),report)
                    },
                    Err(e)=>{report.reason=BoundaryReason::Refused(e);(Self::Flat(d),report)}
                }
            },
            Self::Grouped(g)=>{
                // Direct checked exact flat Vec, no serialization,
                // regeneration or intermediate grouping/scratch copy.
                let mut entries=Vec::new();
                if entries.try_reserve_exact(n).is_err(){report.reason=BoundaryReason::Refused(Error::Allocation);return(Self::Grouped(g),report)}
                let new=match bytes(entries.capacity()){Ok(v)=>v,Err(e)=>{report.reason=BoundaryReason::Refused(e);return(Self::Grouped(g),report)}};
                let peak=match sum_bytes(source,new){Ok(v) if entries.capacity()<=limits.entries&&v<=limits.peak_backing=>v,_=>{
                    report.reason=BoundaryReason::Refused(Error::Budget);return(Self::Grouped(g),report)
                }};
                if !gain(new){report.reason=BoundaryReason::NoGain;return(Self::Grouped(g),report)}
                for e in g.iter_entries(){entries.push(e)}
                debug_assert_eq!(entries.len(),n);
                let d=Delta{identity:g.identity,revision:g.revision,entries,limits:g.limits};
                report.after=Representation::Flat;report.reason=BoundaryReason::Switched;report.new_backing=new;report.actual_conversion_peak=Some(peak);
                (Self::Flat(d),report)
            },
        }
    }
}
