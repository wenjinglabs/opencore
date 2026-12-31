// SPDX-License-Identifier: Apache-2.0
// Appended to the frozen stress driver only in an isolated generated copy.
fn mode(s:&mut SceneService<'_>,expected:RenderMode)->Receipt{
 let q=s.draw().unwrap();assert_eq!(q.mode,expected);assert!(s.front().unwrap().current);q
}
#[derive(Default,Debug)]struct Contract{attempts:u64,complete:u64,failed:u64}
fn count_contract(s:&SceneService<'_>,c:&mut Contract,expected:(u64,u64,u64)){let m=s.counters().1;assert_eq!((m.attempts,m.complete,m.failed),expected);c.attempts+=m.attempts;c.complete+=m.complete;c.failed+=m.failed;}
fn admission_contract(r:&Registry)->Contract{
 let mut checks=Contract::default();
 let ctx=Context::new();let fb=Offscreen::new();let c=CENTERS[0];let mut s=SceneService::new_with_admission(r,41,c,spawn(c),PAYLOAD,SURFACE,budgets(1024*1024),Admission::Stable3).unwrap();
 mode(&mut s,RenderMode::Diagnostic);mode(&mut s,RenderMode::Diagnostic);
 let pixel=capture(&s,&fb);let key=s.front().unwrap().receipt;let tr=trace(&s);let token=s.begin_shift(Shift{dx:1,dy:0,dz:0}).unwrap();
 // Five complete pending draws of the old valid scene do not give new
 // cache admission credit. Stage a real encoded section during each.
 for _ in 0..5{assert!(s.stage_next(token).unwrap());let q=mode(&mut s,RenderMode::Diagnostic);assert_eq!((q.owner_epoch,q.scene_revision),(key.owner_epoch,key.scene_revision));same(&pixel,&capture(&s,&fb));assert_eq!(trace(&s),tr);}
 s.cancel(token).unwrap();mode(&mut s,RenderMode::Diagnostic);mode(&mut s,RenderMode::FloatCache);same(&pixel,&capture(&s,&fb));
 // Already admitted exact old committed cache can draw while pending;
 // admission is not widened and staging is invisible.
 let t=s.begin_shift(Shift{dx:1,dy:0,dz:0}).unwrap();mode(&mut s,RenderMode::FloatCache);
 while s.stage_next(t).unwrap(){}mode(&mut s,RenderMode::FloatCache);same(&pixel,&capture(&s,&fb));s.commit(t).unwrap();
 assert!(!s.front().unwrap().current);for _ in 0..3{mode(&mut s,RenderMode::Diagnostic);}
 // Retaining no cache across changed key makes fourth admission rely on
 // exact original full proof/caps with no old logical cache bytes.
 let q=s.draw().unwrap();assert!(s.front().unwrap().current);assert_ne!(q.owner_epoch,key.owner_epoch);
 assert!(s.memory().cache_gpu_peak<=1024*1024);
 count_contract(&s,&mut checks,(15,15,0));s.close().unwrap();fb.destroy();ctx.destroy();
 // Actual pre-render GL failure gives no successful credit; explicit
 // reset also clears old probation. No uncertain cleanup retry.
 let ctx=Context::new();let mut s=SceneService::new_with_admission(r,41,c,spawn(c),PAYLOAD,SURFACE,budgets(1024*1024),Admission::Stable3).unwrap();
 mode(&mut s,RenderMode::Diagnostic);mode(&mut s,RenderMode::Diagnostic);
 s.inject_gl_error_next();assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::Gl)));s.reset_renderer().unwrap();
 for _ in 0..3{mode(&mut s,RenderMode::Diagnostic);}mode(&mut s,RenderMode::FloatCache);count_contract(&s,&mut checks,(7,6,1));s.close().unwrap();ctx.destroy();
 // Insufficient exact cap stays diagnostic even after repeated valid
 // admission qualification; no automatic widened budget.
 let ctx=Context::new();let mut s=SceneService::new_with_admission(r,41,c,spawn(c),PAYLOAD,SURFACE,budgets(512*1024),Admission::Stable3).unwrap();
 for _ in 0..12{mode(&mut s,RenderMode::Diagnostic);}assert_eq!(s.memory().cache_gpu_peak,0);assert_eq!(s.memory().cache_cpu_peak,0);count_contract(&s,&mut checks,(12,12,0));s.close().unwrap();ctx.destroy();
 // Deliberately inadequate geometry proof (within legal minimal named
 // bound) fails before any front is available, and cannot earn credit.
 let ctx=Context::new();let mut low=budgets(1024*1024);low.vertex_limit=6;
 let mut s=SceneService::new_with_admission(r,41,c,spawn(c),PAYLOAD,SURFACE,low,Admission::Stable3).unwrap();
 for _ in 0..5{assert_eq!(s.draw(),Err(ServiceError::Render(RenderError::Mesh)));assert!(s.front().is_none());assert_eq!(s.counters().1.complete,0)}
 count_contract(&s,&mut checks,(5,0,5));s.close().unwrap();ctx.destroy();assert_eq!((checks.attempts,checks.complete,checks.failed),(39,33,6));checks
}
fn main(){
 let mut args=std::env::args();let _=args.next();let reverse=match args.next().as_deref(){None=>false,Some("--reverse")=>true,Some(_)=>panic!("only --reverse supported")};assert!(args.next().is_none());drop(args);
 let policies=[(1024*1024,Admission::Immediate),(1024*1024,Admission::Stable3),(512*1024,Admission::Immediate),(512*1024,Admission::Stable3)];
 let indexes=if reverse{[3,2,1,0]}else{[0,1,2,3]};
 println!("{{\"type\":\"metadata\",\"schema\":1,\"order\":[{},{},{},{}],\"ticks_per_second\":60,\"draw_every_ticks\":15,\"logical_checkpoints_seconds\":[15,30,60],\"width\":{},\"height\":{},\"clock\":\"process_cpu_and_monotonic_wall_ns\",\"scope\":\"host_mesa_stable_admission_offscreen\"}}",indexes[0],indexes[1],indexes[2],indexes[3],W,H);
 let r=fixtures::registry(false);let mut traces=Vec::with_capacity(N);let mut unused=Vec::new();
 let mut rows:[Vec<Row>;4]=std::array::from_fn(|_|Vec::with_capacity(FRAME_COUNT));let mut stats:[Option<Stats>;4]=std::array::from_fn(|_|None);
 for (n,&idx)in indexes.iter().enumerate(){let(cap,policy)=policies[idx];
  let st=if n==0{run(&r,cap,policy,None,&mut traces,&mut rows[idx])}else{run(&r,cap,policy,Some(&traces),&mut unused,&mut rows[idx])};stats[idx]=Some(st);
 }
 for idx in 1..4{for(a,b)in rows[0].iter().zip(&rows[idx]){assert_eq!(a.trace,b.trace);assert_eq!(a.tick,b.tick);}}
 assert_eq!(traces.len(),N);
 for idx in 0..4{let(cap,policy)=policies[idx];let st=stats[idx].as_ref().unwrap();
  assert_eq!((st.step_count,st.turns,st.jumps,st.shifts,st.teleports,st.invalid,st.exact_cells,st.exact_pixels),(N,36,66,48,5,78,3981312,5548800));
  if cap==512*1024{assert_eq!(st.frame_cache,0)}
  if policy==Admission::Stable3{
   let mut last=None;let mut repeats=0;
   for row in &rows[idx]{let key=(row.receipt.owner_epoch,row.trace.center);
    if last!=Some(key){repeats=0;last=Some(key)}
    if repeats<3{assert_eq!(row.receipt.mode,RenderMode::Diagnostic)}
    repeats+=1;
   }
  }
 }
 for idx in indexes{let(cap,policy)=policies[idx];output(cap,policy,stats[idx].as_ref().unwrap(),&rows[idx]);}
 let contracts=admission_contract(&r);let retire=retirement(&r);
 println!("{{\"type\":\"end\",\"pose_parity_ticks\":{},\"frame_pose_parity\":{},\"admission_contract_attempts\":{},\"admission_contract_complete\":{},\"admission_contract_failed\":{},\"retirement_and_cap_checks\":{},\"status\":\"ok\"}}",N,FRAME_COUNT,contracts.attempts,contracts.complete,contracts.failed,retire);
}
