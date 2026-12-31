// Test-only appended to the generated private transition module; no normal
// bridge/export changes. Exact constructor and original owner are used.
pub fn layout_edit_state()->usize{size_of::<EditState>()}
pub fn layout_optional_editor()->usize{
 #[cfg(compact_editor)]{size_of::<Option<EditBox>>()}
 #[cfg(not(compact_editor))]{size_of::<Option<EditState>>()}
}
pub fn layout_holder_gate(r:&crate::owner::Registry,lim:crate::owner::BudgetLimits){
 let id=crate::generator::identity(r,41,[0x55;16]).unwrap();let l=crate::generator::limits(16).unwrap();
 let frame=crate::owner::Frame::new(crate::owner::Shape::new(1,2).unwrap(),-1,-1,-2).unwrap();
 let air=r.parse_line(ORIGINAL[0]).unwrap().raw();
 let outer=crate::mark();
 // Measure identical policy validation allocations separately; these
 // existing short-lived canonical parsing calls are not editor storage.
 let owner=BudgetedOwner::new_original(r,frame,lim,|_,out|out.fill(air)).unwrap();
 let a=crate::mark();let ro=WindowSession::new(owner,[8.2,16.001,12.2]).unwrap();
 std::hint::black_box(&ro);let b=crate::mark();assert_eq!(b.live,a.live);
 let base_calls=b.calls-a.calls;let base_reallocs=b.reallocs-a.reallocs;
 drop(ro);assert_eq!(crate::mark().live,outer.live);
 #[cfg(compact_editor)]{
  let d=Delta::new(id,l).unwrap();let a=crate::mark();
  let holder=EditBox::try_new(EditState{delta:d,saved_revision:1,last:None}).unwrap();
  std::hint::black_box(&holder);let b=crate::mark();
  assert_eq!(b.calls-a.calls,1);assert_eq!(b.reallocs,a.reallocs);assert_eq!(b.live-a.live,size_of::<EditState>());
  drop(holder);assert_eq!(crate::mark().live,outer.live);
 }
 let owner=BudgetedOwner::new_original(r,frame,lim,|_,out|out.fill(air)).unwrap();
 let d=Delta::new(id,l).unwrap();let a=crate::mark();
 let win=WindowSession::new_editable(owner,[8.2,16.001,12.2],d).unwrap();
 std::hint::black_box(&win);let b=crate::mark();
 let added=b.live-a.live;let calls=b.calls-a.calls-base_calls;
 assert_eq!(b.reallocs-a.reallocs,base_reallocs);
 assert_eq!(calls,usize::from(cfg!(compact_editor)));
 assert_eq!(added,if cfg!(compact_editor){size_of::<EditState>()}else{0});
 drop(win);assert_eq!(crate::mark().live,outer.live);
 let owner=BudgetedOwner::new_original(r,frame,lim,|_,out|out.fill(air)).unwrap();
 let d=Delta::new(id,l).unwrap();
 // Existing invalid pose must drop editor+owner without publishing either.
 assert!(matches!(WindowSession::new_editable(owner,[f32::NAN,0.,0.],d),Err(TransitionError::Pose)));
 assert_eq!(crate::mark().live,outer.live);
 #[cfg(compact_editor)]{
  let owner=BudgetedOwner::new_original(r,frame,lim,|_,out|out.fill(air)).unwrap();
  let d=Delta::new(id,l).unwrap();let n=crate::FAILS.load(crate::Relaxed);
  crate::FAIL.store(size_of::<EditState>(),crate::Relaxed);
  let x=WindowSession::new_editable(owner,[8.2,16.001,12.2],d);
  assert!(matches!(x,Err(TransitionError::Budget(BudgetError::Allocation))));
  assert_eq!(crate::FAIL.load(crate::Relaxed),0);assert_eq!(crate::FAILS.load(crate::Relaxed),n+1);
  assert_eq!(crate::mark().live,outer.live);
 }
 println!("PASS actual holder allocation calls={} bytes={} no realloc; exact drop, invalid pose drop, compact fail injection prepublication={}",calls,added,cfg!(compact_editor));
}
