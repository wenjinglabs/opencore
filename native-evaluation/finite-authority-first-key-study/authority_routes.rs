include!("math_routes.rs");
const AUTH_ROUTES:[&str;14]=["idle","square","wall_jump","mixed","seam","edited","look_only","zero_dt_jump","diagonal","fractional","nonfinite","alternating","horizon_only","stale_step"];
fn authority_control(s:&mut Session,route:&str,i:usize,expected:finite::Horizon,stale:finite::Horizon,d:&mut u64){
 match route{
  "horizon_only"=>{let h=std::hint::black_box(s.horizon());for x in [h.owner^expected.owner,h.owner_epoch,h.scene_revision,h.delta_revision,h.generation]{*d=mix(*d,x)}},
  "stale_step"=>{assert_eq!(s.step(std::hint::black_box(stale),0.016,1.,0.),Err(finite::Error::Stale));*d=mix(*d,1)},
  _=>control_full(s,route,i),
 }
}
fn authority_stale(h:finite::Horizon)->finite::Horizon{finite::Horizon{owner:h.owner^u64::MAX,..h}}
