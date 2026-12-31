// Link-only actual original motion + full ring route; export retains
// checked methods for actual GLES/EGL linker resolution, does NOT execute.
include!("modules-ring.rs");include!("fixture-copy.rs");include!("fixture-ring.rs");
fn original<'r,'c>(r:&'r Registry,c:&'c CopyContext,s:Surface)->Base<'r,'c>{Base::new(r,c,s,1024*1024,Center{x:-2,layer:-4,z:0},[24.5,16.001,28.5])}
fn optimized<'r,'c>(r:&'r Registry,c:&'c rp::CopyContext,s:Surface)->Ring<'r,'c>{Ring::new(r,c,s,1024*1024,Center{x:-2,layer:-4,z:0},[24.5,16.001,28.5])}
fn full_a(e:&mut Base<'_,'_>)->SwapWork{e.look(0.01,0.02);e.jump(0.06,1.,0.5);let p=e.pose();std::hint::black_box(e.ray([p[0],p[1]+1.62,p[2]],[0.,-1.,0.],5.));let _=e.draw();e.swap()}
fn full_b(e:&mut Ring<'_,'_>)->SwapWork{e.look(0.01,0.02);e.jump(0.06,1.,0.5);let p=e.pose();std::hint::black_box(e.ray([p[0],p[1]+1.62,p[2]],[0.,-1.,0.],5.));let _=e.draw();e.swap()}
#[unsafe(no_mangle)]pub extern "C" fn opencore_scene_ring_link_probe()->usize{
 std::hint::black_box(original as usize);std::hint::black_box(optimized as usize);std::hint::black_box(full_a as usize);std::hint::black_box(full_b as usize);
 storage_sizes().0
}
