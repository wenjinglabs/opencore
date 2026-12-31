// SPDX-License-Identifier: Apache-2.0
//! Actual Mesa integrated scene experiment; authored synthetic data only.
#![allow(dead_code)]
mod owner;mod adapter;mod controller;mod world;mod flat_render;
mod materials{include!("materials.rs");}
mod mesh3;mod diagnostic;mod fixtures;mod reference;mod packed_gl;
use owner::{Registry,Shape,Frame,Key,Entry,BudgetedOwner,BudgetLimits,BudgetError,OwnerError,Ticket,HOT_BYTES,HOT_CELLS,WIRE_BYTES,codec::{ColdSection,self}};
use adapter::{WindowSession,LocalFrame,MoveMode,TransitionError};
use mesh3::{Anchor,Palette,Path,Stats,Signature};
use diagnostic::{Diagnostic,Work};
use packed_gl::{MeshCache,ContextToken,Limits,CacheWork,CacheError};
use flat_render::Renderer;
use std::collections::BTreeMap;
include!("egl_helpers.rs");include!("context.rs");
const SECTION_LIMIT:usize=18;
const VERTEX_LIMIT:usize=32768;
const DIAG_CPU_LIMIT:usize=VERTEX_LIMIT*24;
const DIAG_GPU_LOGICAL_OLD_NEW_LIMIT:usize=2*VERTEX_LIMIT*24;
const FLOAT_GPU_LIMIT:usize=(SECTION_LIMIT+1)*VERTEX_LIMIT*24;
const PACKED_GPU_LIMIT:usize=FLOAT_GPU_LIMIT/6;
fn same(a:&Pixels,b:&Pixels){assert_eq!(a.color,b.color);assert_eq!(a.depth,b.depth)}
fn different(a:&Pixels,b:&Pixels)->bool{a.color!=b.color||a.depth!=b.depth}
fn frame(cx:i32,cy:i32,cz:i32)->Frame{Frame::new(Shape::new(1,2).unwrap(),cx,cz,cy).unwrap()}
fn cap(f:Frame)->BudgetLimits{let n=f.keys().count();BudgetLimits{bytes:2*n*HOT_BYTES+3*WIRE_BYTES,slots:2*n+3,jobs:2}}
fn small(f:Frame)->BudgetLimits{let n=f.keys().count();BudgetLimits{bytes:n*HOT_BYTES+2*WIRE_BYTES,slots:n+2,jobs:1}}
fn lim<const P:bool>()->Limits{Limits{entries:SECTION_LIMIT,expanded_vertices:VERTEX_LIMIT,
    cpu_backing_bytes:MeshCache::<P>::cpu_required(SECTION_LIMIT,VERTEX_LIMIT).unwrap(),
    gpu_logical_bytes:if P{PACKED_GPU_LIMIT}else{FLOAT_GPU_LIMIT}}}
fn sample(ids:[u16;10],origin:[i32;3],variant:bool,p:[i32;3])->u16{
    let [x,y,z]=std::array::from_fn(|i|p[i]-origin[i]);
    // Synthetic flat floor plus distinctly colored walls/pillars near
    // camera, including vertical seam and unsupported cells. The same
    // absolute source function used for overlap; translated identical
    // scenes use same relative geometry.
    let id=if y==19{if variant{4}else{3}}
    else if (z==8||z==-8)&&(18..=29).contains(&x)&&(20..=25).contains(&y){if variant{7}else{5}}
    else if (x==10||x==34)&&(4..=20).contains(&z)&&(20..=24).contains(&y){if variant{6}else{7}}
    else if x==19&&z==12&&(20..=22).contains(&y){9}
    else if (x==16||x==32)&&z==13&&y==16{7}
    else{0};ids[id]
}
fn raw(k:Key,mut f:impl FnMut([i32;3])->u16)->[u16;HOT_CELLS]{
    std::array::from_fn(|i|f([k.x*16+(i%16)as i32,k.y*16+(i/256)as i32,k.z*16+((i/16)%16)as i32]))
}
fn init<'r>(r:&'r Registry,f:Frame,l:BudgetLimits,mut source:impl FnMut([i32;3])->u16)->BudgetedOwner<'r>{
    BudgetedOwner::new_original(r,f,l,|k,c|*c=raw(k,&mut source)).unwrap()
}
fn stage_all(s:&mut WindowSession<'_>,r:&Registry,t:Ticket,mut source:impl FnMut([i32;3])->u16){
    for i in 0..s.incoming(t).unwrap().len(){let k=s.incoming(t).unwrap()[i];let mut j=s.reserve_job(t,k).unwrap();j.encode(r,&raw(k,&mut source)).unwrap();s.stage(&j).unwrap();}
}
#[derive(PartialEq,Eq)]
struct State{frame:Frame,epoch:u64,pose:[u32;6],cells:Vec<(Key,Entry,Box<[u16;HOT_CELLS]>)>}
fn state(s:&WindowSession<'_>)->State{
    State{frame:s.frame(),epoch:s.epoch(),pose:s.pose().map(f32::to_bits),
        cells:s.frame().keys().map(|k|{let v=s.view(k).unwrap();(k,v.stamp,Box::new(*v.cells))}).collect()}
}
fn unchanged(s:&WindowSession<'_>,before:&State){assert!(state(s)==*before,"old committed world or pose changed");assert!(s.clear_body());}
fn retained_exact(s:&WindowSession<'_>,before:&State){
    for (k,e,c) in &before.cells{
        if s.frame().contains(*k){let v=s.view(*k).unwrap();assert_eq!(v.stamp,*e);assert_eq!(v.cells,c.as_ref());}
    }
}
fn signature(o:&owner::PayloadOwner<'_>,p:&Palette,k:Key)->Signature{
    let center=o.entry(k).expect("current center");
    let neighbors=[[1,0,0],[-1,0,0],[0,1,0],[0,-1,0],[0,0,1],[0,0,-1]].map(|d|
        o.entry(Key{x:k.x+d[0],y:k.y+d[1],z:k.z+d[2]}));
    let expected=Signature{center,neighbors,policy:p.fingerprint()};
    assert_eq!(mesh3::signature(o,p,k).unwrap(),expected);
    expected
}
struct Geo{key:Key,sig:Signature,bytes:usize,stats:Stats}
#[derive(Default)]
struct Model{live:BTreeMap<Key,(Signature,usize)>,peak:usize}
impl Model{
    fn expected(&mut self,f:Frame,id:u64,sections:&[Geo])->CacheWork{
        let old=self.live.len();self.live.retain(|k,(s,_)|f.contains(*k)&&s.center.owner_id==id);
        let mut w=CacheWork{evictions:old-self.live.len(),..Default::default()};
        let mut live=self.live.values().map(|v|v.1).sum::<usize>();
        for g in sections{
            match self.live.get(&g.key){
                Some((sig,b))if *sig==g.sig=>{w.hits+=1;assert_eq!(*b,g.bytes);}
                old=>{
                    self.peak=self.peak.max(live+g.bytes);
                    if let Some((_,b))=old{live-=*b;w.evictions+=1;}
                    live+=g.bytes;self.live.insert(g.key,(g.sig,g.bytes));w.rebuilds+=1;
                    if g.bytes>0{w.uploads+=1;w.upload_bytes+=g.bytes;}
                }
            }
            w.sections+=1;w.draws+=usize::from(g.bytes>0);w.stats.add(g.stats).unwrap();
        }
        assert_eq!(live,self.live.values().map(|v|v.1).sum());w
    }
    fn check<const P:bool>(&self,c:&MeshCache<P>){
        let ratio=if P{6}else{1};let m=c.memory();
        assert_eq!(m.entries,self.live.len());assert_eq!(m.vbos,self.live.values().filter(|v|v.1>0).count());
        assert_eq!(m.gpu_live,self.live.values().map(|v|v.1/ratio).sum::<usize>());
        assert_eq!(m.gpu_peak_old_plus_incoming,self.peak/ratio);
        assert_eq!(m.cpu_named_bound,lim::<P>().cpu_backing_bytes);
        assert!(m.gpu_peak_old_plus_incoming<=lim::<P>().gpu_logical_bytes);
        for(&k,(s,_))in &self.live{assert_eq!(c.resident_signature(k),Some(*s));}
    }
}
#[derive(Default)]
struct Meter{
    frames:usize,payload_reserved_peak:usize,payload_limit_max:usize,payload_retained_peak:usize,metadata_peak:usize,
    payload_slots_peak:usize,job_peak:usize,diag_scratch_peak:usize,diag_logical_live_peak:usize,
    diag_old_plus_new_peak:usize,cache_float_live_peak:usize,cache_packed_live_peak:usize,
    cache_hits:usize,cache_rebuilds:usize,cache_upload_bytes:usize,
    unchanged_fail_frames:usize,success_frames:usize,stale_anchor_refusals:usize,pending_frames:usize,
}
struct Renderers{
    flat:Renderer,diag:Diagnostic,float:MeshCache<false>,packed:MeshCache<true>,
    model:Model,meter:Meter,rev:u64,
}
impl Renderers{
    fn new(p:&Palette,t:&ContextToken)->Self{
        let mut flat=Renderer::new().unwrap();flat.resize(W,H);
        Self{flat,diag:Diagnostic::new(SECTION_LIMIT,VERTEX_LIMIT).unwrap(),
            float:MeshCache::new(p,t,lim::<false>()).unwrap(),packed:MeshCache::new(p,t,lim::<true>()).unwrap(),
            model:Model::default(),meter:Meter::default(),rev:0}
    }
    fn draw(&mut self,fb:&Offscreen,t:&ContextToken,p:&Palette,s:&WindowSession<'_>,expect_warm:bool)->Pixels{
        let scene=s.scene_view(W,H).unwrap();let o=scene.owner();let anch=scene.anchor();let m=scene.matrix();
        assert_eq!(o.frame(),s.frame());assert_eq!(s.local_frame().anchor(),[anch.key().x*16,anch.key().y*16,anch.key().z*16]);
        let mut flat=Vec::new();let mut sections=Vec::new();let mut st=Stats::default();let mut sum=0usize;let mut draws=0;
        let mut logical=self.diag.memory().1;let mut diag_peak=logical;
        for k in o.frame().keys(){
            let (v,stats,_)=reference::section(o,k);
            let bytes=v.len()*24;assert!(v.len()<=VERTEX_LIMIT);sum+=bytes;st.add(stats).unwrap();
            if bytes>0{draws+=1;diag_peak=diag_peak.max(logical+bytes);logical=bytes;self.meter.diag_logical_live_peak=self.meter.diag_logical_live_peak.max(bytes);}
            sections.push(Geo{key:k,sig:signature(o,p,k),bytes,stats});
            let a=anch.key();let offset=[k.x-a.x,k.y-a.y,k.z-a.z].map(|v|(v*16)as f32);
            flat.extend(v.into_iter().map(|v|world::Vertex{position:std::array::from_fn(|i|v.position[i]+offset[i]),color:v.color}));
        }
        if draws==0{logical=0;}
        assert!(diag_peak<=DIAG_GPU_LOGICAL_OLD_NEW_LIMIT);
        self.meter.diag_old_plus_new_peak=self.meter.diag_old_plus_new_peak.max(diag_peak);
        let id=sections.first().unwrap().sig.center.owner_id;
        let model=self.model.expected(o.frame(),id,&sections);
        if expect_warm{assert_eq!(model.hits,SECTION_LIMIT);assert_eq!(model.rebuilds,0);assert_eq!(model.upload_bytes,0);}
        self.rev+=1;
        let order=if self.rev%2==0{[0,1,2,3]}else{[3,2,1,0]};
        let mut pixels:[Option<Pixels>;4]=[None,None,None,None];let mut dw=None;let mut fw=None;let mut pw=None;
        for i in order{
            fb.begin();
            match i{
                0=>dw=Some(self.diag.draw(o,p,anch,m,W,H,match self.rev%3{0=>Path::Scalar,1=>Path::Indexed,_=>Path::Classes}).unwrap()),
                1=>self.flat.draw(&flat,self.rev,m).unwrap(),
                2=>fw=Some(self.float.draw(t,o,p,anch,m,W,H).unwrap()),
                _=>pw=Some(self.packed.draw(t,o,p,anch,m,W,H).unwrap()),
            }
            pixels[i]=Some(fb.snapshot());
        }
        let [a,b,c,d]=pixels.map(Option::unwrap);same(&a,&b);same(&a,&c);same(&a,&d);
        assert!(a.depth.chunks_exact(4).any(|q|q!=[255;4]),"fixture must have real geometry");
        let actual=dw.unwrap();assert_eq!(actual,Work{sections:sections.len(),draws,upload_bytes:sum,stats:st});
        let fw=fw.unwrap();assert_eq!(fw,model);let mut ratio=fw;ratio.upload_bytes/=6;assert_eq!(pw.unwrap(),ratio);
        self.model.check(&self.float);self.model.check(&self.packed);
        let (scratch,live)=self.diag.memory();assert!(scratch<=DIAG_CPU_LIMIT);assert_eq!(live,logical);
        self.meter.diag_scratch_peak=self.meter.diag_scratch_peak.max(scratch);
        let b=s.budget();let v=s.owner_memory();assert!(b.peak_bytes<=b.limits.bytes&&b.peak_slots<=b.limits.slots&&b.peak_jobs<=b.limits.jobs);
        self.meter.payload_reserved_peak=self.meter.payload_reserved_peak.max(b.peak_bytes);
        self.meter.payload_limit_max=self.meter.payload_limit_max.max(b.limits.bytes);
        self.meter.payload_retained_peak=self.meter.payload_retained_peak.max(v.peak_retained_bytes);
        self.meter.metadata_peak=self.meter.metadata_peak.max(v.peak_metadata_bytes);
        self.meter.payload_slots_peak=self.meter.payload_slots_peak.max(b.peak_slots);self.meter.job_peak=self.meter.job_peak.max(b.peak_jobs);
        self.meter.cache_float_live_peak=self.meter.cache_float_live_peak.max(self.float.memory().gpu_live);
        self.meter.cache_packed_live_peak=self.meter.cache_packed_live_peak.max(self.packed.memory().gpu_live);
        self.meter.frames+=1;self.meter.cache_hits+=fw.hits;self.meter.cache_rebuilds+=fw.rebuilds;self.meter.cache_upload_bytes+=fw.upload_bytes;
        if s.pending_ticket().is_some(){self.meter.pending_frames+=1;}
        a
    }
    fn unchanged_draw(&mut self,fb:&Offscreen,t:&ContextToken,p:&Palette,s:&WindowSession<'_>,old:&State,px:&Pixels){
        unchanged(s,old);let fresh=self.draw(fb,t,p,s,true);same(px,&fresh);self.meter.unchanged_fail_frames+=1;
    }
    fn reject_stale_anchor(&mut self,fb:&Offscreen,t:&ContextToken,p:&Palette,s:&WindowSession<'_>,stale:&Anchor,old_m:&[f32;16],expected:&Pixels){
        let scene=s.scene_view(W,H).unwrap();let o=scene.owner();assert!(!stale.matches(o.frame()));
        let fm=self.float.memory();let pm=self.packed.memory();let dm=self.diag.memory();
        fb.begin();assert!(self.diag.draw(o,p,stale,old_m,W,H,Path::Indexed).is_err());same(expected,&fb.snapshot());
        fb.begin();assert_eq!(self.float.draw(t,o,p,stale,old_m,W,H),Err(CacheError::View));same(expected,&fb.snapshot());
        fb.begin();assert_eq!(self.packed.draw(t,o,p,stale,old_m,W,H),Err(CacheError::View));same(expected,&fb.snapshot());
        assert_eq!(self.float.memory(),fm);assert_eq!(self.packed.memory(),pm);assert_eq!(self.diag.memory(),dm);
        self.meter.stale_anchor_refusals+=3;
    }
    fn destroy(&mut self,t:&ContextToken){self.float.destroy(t).unwrap();self.packed.destroy(t).unwrap();self.diag.destroy().unwrap();self.flat.destroy();}
}
fn route(rr:&mut Renderers,fb:&Offscreen,t:&ContextToken,p:&Palette,r:&Registry,ids:[u16;10],cx:i32,cy:i32,cz:i32)->Vec<Pixels>{
    let a=frame(cx,cy,cz);let horizontal=frame(cx+1,cy,cz-1);let vertical=frame(cx+1,cy+1,cz-1);
    let origin=LocalFrame::from_frame(a).anchor();
    let source=|pos|sample(ids,origin,false,pos);
    let mut s=WindowSession::new(init(r,a,cap(a),source),[24.5,20.001,24.5]).unwrap();
    s.step(0.,0.,0.,0.03,-0.02,true).unwrap();assert_eq!(s.pose()[5],7.6);
    let mut snapshots=Vec::new();let initial=rr.draw(fb,t,p,&s,false);
    // Every successful move is preceded by actual rendered pending frame;
    // exact old world, no pose changes, cache full warm hits.
    let old=state(&s);let global=s.global_position();let stale=Anchor::from_local_min(a).unwrap();let old_m=s.view_projection(W as f32/H as f32);
    let q=s.begin(horizontal,MoveMode::KeepPose).unwrap();stage_all(&mut s,r,q,source);
    rr.unchanged_draw(fb,t,p,&s,&old,&initial);s.commit(q).unwrap();retained_exact(&s,&old);assert_eq!(s.global_position(),global);
    assert_eq!(&s.pose()[3..],&[f32::from_bits(old.pose[3]),f32::from_bits(old.pose[4]),f32::from_bits(old.pose[5])]);
    let horiz=rr.draw(fb,t,p,&s,false);rr.meter.success_frames+=1;rr.reject_stale_anchor(fb,t,p,&s,&stale,&old_m,&horiz);
    let old=state(&s);let stale=Anchor::from_local_min(horizontal).unwrap();let old_m=s.view_projection(W as f32/H as f32);
    let q=s.begin(vertical,MoveMode::KeepPose).unwrap();stage_all(&mut s,r,q,source);
    rr.unchanged_draw(fb,t,p,&s,&old,&horiz);s.commit(q).unwrap();retained_exact(&s,&old);assert_eq!(s.global_position(),global);
    let vert=rr.draw(fb,t,p,&s,false);rr.meter.success_frames+=1;rr.reject_stale_anchor(fb,t,p,&s,&stale,&old_m,&vert);
    let far=if cx>=0{frame(-1_874_999,31,1_874_999)}else{frame(1_874_999,32,-1_874_999)};
    let far_origin=LocalFrame::from_frame(far).anchor();let far_source=|pos|sample(ids,far_origin,true,pos);
    let old=state(&s);let stale=Anchor::from_local_min(vertical).unwrap();let old_m=s.view_projection(W as f32/H as f32);let q=s.begin(far,MoveMode::Teleport([24.5,20.001,24.5])).unwrap();stage_all(&mut s,r,q,far_source);
    rr.unchanged_draw(fb,t,p,&s,&old,&vert);s.commit(q).unwrap();assert_eq!(&s.pose()[..3],&[24.5,20.001,24.5]);assert_eq!(s.pose()[5],0.);
    assert_eq!(s.pose()[3].to_bits(),old.pose[3]);assert_eq!(s.pose()[4].to_bits(),old.pose[4]);
    let tele=rr.draw(fb,t,p,&s,false);rr.meter.success_frames+=1;assert!(different(&vert,&tele),"far variant must change pixels");rr.reject_stale_anchor(fb,t,p,&s,&stale,&old_m,&tele);
    let old=state(&s);
    // Actual malformed encoded payload: wrong CRC and no pose or frame
    // publication. Render while live bad job retained, then after cancel.
    let q=s.begin(a,MoveMode::Teleport([24.5,20.001,24.5])).unwrap();
    let k=s.incoming(q).unwrap()[0];let bytes=ColdSection::encode(r,r.fingerprint(),[k.x*16,k.y*16,k.z*16],&raw(k,source)).unwrap();let mut bad=bytes.bytes().to_vec();
    *bad.last_mut().unwrap()^=1;let mut job=s.reserve_job(q,k).unwrap();job.fill_bytes(&bad).unwrap();
    assert_eq!(s.stage(&job),Err(TransitionError::Budget(BudgetError::Owner(OwnerError::Codec(codec::Error::Checksum)))));
    rr.unchanged_draw(fb,t,p,&s,&old,&tele);
    let k2=s.incoming(q).unwrap()[1];let mut wrong=s.reserve_job(q,k2).unwrap();wrong.fill_bytes(bytes.bytes()).unwrap();
    assert_eq!(s.stage(&wrong),Err(TransitionError::Budget(BudgetError::Owner(OwnerError::Origin))));
    rr.unchanged_draw(fb,t,p,&s,&old,&tele);drop(wrong);
    s.cancel(q).unwrap();assert_eq!(s.stage(&job),Err(TransitionError::Stale));assert_eq!(s.budget().current_jobs,1);
    rr.unchanged_draw(fb,t,p,&s,&old,&tele);drop(job);
    // Fully staged body-blocked target, including unsupported builtin raw0.
    let blocked=[origin[0]+24,origin[1]+20,origin[2]+24];let q=s.begin(a,MoveMode::Teleport([24.5,20.001,24.5])).unwrap();
    stage_all(&mut s,r,q,|pos|if pos==blocked{0}else{source(pos)});
    rr.unchanged_draw(fb,t,p,&s,&old,&tele);assert_eq!(s.commit(q),Err(TransitionError::Blocked));
    rr.unchanged_draw(fb,t,p,&s,&old,&tele);s.cancel(q).unwrap();
    rr.unchanged_draw(fb,t,p,&s,&old,&tele);
    // Fully staged clear target, deliberately cancelled with actual live
    // worker result retained. Same frame/pixels even after cancel.
    let q=s.begin(a,MoveMode::Teleport([24.5,20.001,24.5])).unwrap();let mut live=None;
    for i in 0..s.incoming(q).unwrap().len(){
        let k=s.incoming(q).unwrap()[i];let mut j=s.reserve_job(q,k).unwrap();j.encode(r,&raw(k,source)).unwrap();s.stage(&j).unwrap();
        if i+1==SECTION_LIMIT{live=Some(j)}
    }
    assert!(live.is_some());rr.unchanged_draw(fb,t,p,&s,&old,&tele);s.cancel(q).unwrap();
    assert_eq!(s.budget().current_jobs,1);rr.unchanged_draw(fb,t,p,&s,&old,&tele);drop(live);
    assert_eq!(s.budget().current_jobs,0);
    snapshots.extend([initial,horiz,vert,tele]);snapshots
}
fn guards(rr:&mut Renderers,fb:&Offscreen,t:&ContextToken,p:&Palette,r:&Registry,ids:[u16;10]){
    let a=frame(-3,-7,-4);let b=frame(-2,-7,-5);let far=frame(100,2,100);
    let origin=LocalFrame::from_frame(a).anchor();let source=|pos|sample(ids,origin,false,pos);
    let mut budget=WindowSession::new(init(r,a,small(a),source),[24.5,20.001,24.5]).unwrap();
    let px=rr.draw(fb,t,p,&budget,false);let old=state(&budget);
    assert_eq!(budget.begin(far,MoveMode::Teleport([24.5,20.001,24.5])),Err(TransitionError::Budget(BudgetError::Budget)));
    rr.unchanged_draw(fb,t,p,&budget,&old,&px);
    for pin in [false,true]{
        let mut o=init(r,a,cap(a),source);let leaving=a.keys().find(|&k|!b.contains(k)).unwrap();let s=o.entry(leaving).unwrap();
        if pin{o.set_pin(s,true).unwrap();}else{let old=o.view(leaving).unwrap().cells[0];let new=o.bound_line(if old==ids[7]{materials::ORIGINAL[0]}else{materials::ORIGINAL[7]}).unwrap();o.edit(s,0,old,new).unwrap();}
        let mut s=WindowSession::new(o,[24.5,20.001,24.5]).unwrap();let px=rr.draw(fb,t,p,&s,false);let old=state(&s);
        let error=if pin{owner::Error::Pinned}else{owner::Error::Dirty};
        assert_eq!(s.begin(b,MoveMode::KeepPose),Err(TransitionError::Budget(BudgetError::Owner(OwnerError::Planner(error)))));
        rr.unchanged_draw(fb,t,p,&s,&old,&px);
    }
}
fn main(){
    let reg=fixtures::registry(false);let ids=fixtures::ids(&reg);let p=Palette::new(&reg).unwrap();
    let ctx=Context::new();let fb=Offscreen::new();let token=ContextToken::new().unwrap();let mut rr=Renderers::new(&p,&token);
    let mut baseline=None;
    for (cx,cy,cz)in [(0,0,0),(-3,-7,-4),(1_874_998,-64,-1_874_998),(-1_874_999,61,1_874_999)]{
        let scene=route(&mut rr,&fb,&token,&p,&reg,ids,cx,cy,cz);
        if let Some(prev)=baseline.as_ref(){for (a,b)in scene.iter().zip(prev){same(a,b)}}else{baseline=Some(scene);}
    }
    guards(&mut rr,&fb,&token,&p,&reg,ids);
    let m=&rr.meter;let f=rr.float.memory();let p=rr.packed.memory();
    println!("{{\"scope\":\"synthetic_mesa_actual_scene_transition\",\"frames_per_path\":{},\"pixels_per_path\":{},\"paths\":4,\"successful_window_frames\":{},\"unchanged_failure_or_pending_frames\":{},\"pending_frames\":{},\"stale_anchor_refusals\":{},\"payload_reserved_peak\":{},\"payload_limit_max\":{},\"payload_retained_peak\":{},\"owner_metadata_peak\":{},\"payload_slots_peak\":{},\"leased_jobs_peak\":{},\"diagnostic_scratch_peak\":{},\"diagnostic_scratch_limit\":{},\"diagnostic_logical_vbo_live_peak\":{},\"diagnostic_logical_old_plus_incoming_peak\":{},\"diagnostic_logical_old_plus_incoming_limit\":{},\"cache_float_cpu_named_bound\":{},\"cache_packed_cpu_named_bound\":{},\"cache_float_logical_live_peak\":{},\"cache_packed_logical_live_peak\":{},\"cache_float_old_plus_incoming_peak\":{},\"cache_packed_old_plus_incoming_peak\":{},\"cache_float_gpu_limit\":{},\"cache_packed_gpu_limit\":{},\"cache_hits\":{},\"cache_rebuilds\":{},\"cache_float_upload_bytes\":{}}}",
        m.frames,m.frames*W as usize*H as usize,m.success_frames,m.unchanged_fail_frames,m.pending_frames,m.stale_anchor_refusals,
        m.payload_reserved_peak,m.payload_limit_max,m.payload_retained_peak,m.metadata_peak,m.payload_slots_peak,m.job_peak,m.diag_scratch_peak,DIAG_CPU_LIMIT,m.diag_logical_live_peak,m.diag_old_plus_new_peak,DIAG_GPU_LOGICAL_OLD_NEW_LIMIT,
        f.cpu_named_bound,p.cpu_named_bound,m.cache_float_live_peak,m.cache_packed_live_peak,f.gpu_peak_old_plus_incoming,p.gpu_peak_old_plus_incoming,FLOAT_GPU_LIMIT,PACKED_GPU_LIMIT,m.cache_hits,m.cache_rebuilds,m.cache_upload_bytes);
    rr.destroy(&token);fb.destroy();ctx.destroy();
}
