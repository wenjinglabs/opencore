// Crate-private explicit benchmark policy, never auto-selected and never
// stored in persistent data. One shared owner/session implementation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ExperimentPath{A,F}
enum ScopeWire{A(ColdSection),F(codec_f::ColdSection)}
impl ScopeWire{
 fn encode(r:&Registry,fp:[u8;32],o:[i32;3],cells:&[u16;HOT_CELLS],path:ExperimentPath)->Result<Self,codec::Error>{
  match path{ExperimentPath::A=>Ok(Self::A(ColdSection::encode(r,fp,o,cells)?)),ExperimentPath::F=>Ok(Self::F(codec_f::ColdSection::encode(r,fp,o,cells)?))}
 }
 fn bytes(&self)->&[u8]{match self{Self::A(x)=>x.bytes(),Self::F(x)=>x.bytes()}}
 fn backing_bytes(&self)->usize{self.bytes().len()}
}
enum OpenWire<'a>{A(ColdSection),F(codec_f::CheckedSection<'a>)}
impl<'a> OpenWire<'a>{
 fn parse(r:&Registry,b:&'a[u8],path:ExperimentPath)->Result<Self,codec::Error>{
  match path{ExperimentPath::A=>Ok(Self::A(ColdSection::parse(r,b)?)),ExperimentPath::F=>Ok(Self::F(codec_f::CheckedSection::parse(r,b)?))}
 }
 fn origin(&self)->[i32;3]{match self{Self::A(x)=>x.origin(),Self::F(x)=>x.origin()}}
 fn decode_into(&self,r:&Registry,out:&mut [u16;HOT_CELLS],p:DecodePath)->Result<(),codec::Error>{
  match self{Self::A(x)=>x.decode_into(r,out,p),Self::F(x)=>x.decode_into(r,out,p)}
 }
}
// Actual wire capture for bounded preflight only. Absent in timed runs
// except symmetric TLS Option check. Single synchronous benchmark
// thread; immutable captures, at most 36 valid route wires. No capture
// callback or external input in normal benchmark.
const EXPERIMENT_WIRE_CAP:usize=36;
std::thread_local!{static EXPERIMENT_CAPTURE:std::cell::RefCell<Option<Vec<(Key,Box<[u8]>)>>>=const{std::cell::RefCell::new(None)};}
pub(crate) fn experiment_begin_capture(){
 EXPERIMENT_CAPTURE.with(|x|{let mut v=x.borrow_mut();assert!(v.is_none());*v=Some(Vec::with_capacity(EXPERIMENT_WIRE_CAP))})
}
fn experiment_capture(k:Key,b:&[u8]){
 EXPERIMENT_CAPTURE.with(|x|if let Some(v)=x.borrow_mut().as_mut(){assert!(v.len()<EXPERIMENT_WIRE_CAP&&b.len()<=codec::MAX_BYTES);v.push((k,b.into()))})
}
pub(crate) fn experiment_end_capture()->Vec<(Key,Box<[u8]>)>{
 EXPERIMENT_CAPTURE.with(|x|x.borrow_mut().take().expect("active capture"))
}
pub(crate) fn experiment_reset_capture(){EXPERIMENT_CAPTURE.with(|x|{x.borrow_mut().take();})}
