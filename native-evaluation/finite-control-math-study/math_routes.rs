const ALL_ROUTES:[&str;12]=["idle","square","wall_jump","mixed","seam","edited","look_only","zero_dt_jump","diagonal","fractional","nonfinite","alternating"];
const INPUTS:[u32;20]=[0,0x80000000,0x00000001,0x80000001,0x3f7fffff,0x3f800000,0x3f800001,0xbf800000,0x3f3504f3,0x3f3504f4,0x3f3504f2,0x3eaaaaab,0xbeaaaaab,0x7f800000,0xff800000,0x7fc00000,0x7fa00001,0xffc01001,0x7f7fffff,0xff7fffff];
fn sample_input(i:usize)->f32{f32::from_bits(INPUTS[i%INPUTS.len()])}
fn control_full(s:&mut Session,route:&str,i:usize){
 if ROUTES.contains(&route){control(s,route,i);return}
 let h=s.horizon();
 match route{
  "zero_dt_jump"=>s.jump(h,if i&1==0{0.0}else{-0.0},sample_input(i),sample_input(i*7+1)).unwrap(),
  "diagonal"=>{let x=if i&128==0{1.0}else{-1.0};let z=if i&64==0{1.0}else{-1.0};s.step(h,0.016,x,z).unwrap()},
  "fractional"=>{let a=[0.25,-0.5,0.5,0.99999994,0.70710677,0.7071068,-0.0,0.1];s.step(h,0.016,a[i&7],a[(i/7)&7]).unwrap()},
  "nonfinite"=>{let q=i.wrapping_mul(0x9e3779b1)^i.rotate_left(13);match i%4{
   0=>s.look(h,sample_input(q),sample_input(q>>5)).unwrap(),
   1=>s.jump(h,sample_input(q>>9),sample_input(q>>3),sample_input(q>>7)).unwrap(),
   _=>s.step(h,if i%3==0{0.016}else{sample_input(q>>11)},sample_input(q),sample_input(q>>3)).unwrap(),
  }},
  "alternating"=>match i%5{
    0=>s.look(h,0.03,-0.01).unwrap(),
    1=>s.step(h,0.016,0.,-0.).unwrap(),
    2=>s.jump(h,0.,0.7,0.7).unwrap(),
    3=>s.step(h,0.016,1.,1.).unwrap(),
    _=>s.step(h,0.016,0.5,-0.2).unwrap(),
  },
  _=>panic!("fixed extra route")
 }
}
