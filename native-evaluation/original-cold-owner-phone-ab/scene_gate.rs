#![allow(dead_code)]
include!("modules.rs");
use std::io::{self,Write};
fn bytes<W:Write>(w:&mut W,b:&[u8]){w.write_all(&(b.len()as u64).to_le_bytes()).unwrap();w.write_all(b).unwrap();}
fn record<W:Write>(w:&mut W,s:&original::OriginalSession,wire_count:&mut usize){
 let c=s.center();let counts=s.counters();
 bytes(w,format!("{c:?}|{:?}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",s.frame(),s.epoch(),s.revision(),s.phase(),s.pose().map(f32::to_bits),s.global_position().map(f64::to_bits),s.budget(),s.owner_memory(),counts).as_bytes());
 for k in s.frame().keys(){let v=s.view(k).unwrap();let mut stamp=v.stamp;assert_eq!(stamp.owner_id,s.owner_id());stamp.owner_id=0;
  bytes(w,format!("{k:?}|{stamp:?}|{:?}|{:?}",v.origin,v.fingerprint).as_bytes());let mut raw=[0u8;HOT_BYTES];for (dst,&x) in raw.chunks_exact_mut(2).zip(v.cells){dst.copy_from_slice(&x.to_le_bytes())}bytes(w,&raw);
 }
 let wires=owner::experiment_end_capture();owner::experiment_begin_capture();*wire_count+=wires.len();w.write_all(&(wires.len()as u64).to_le_bytes()).unwrap();for(k,b)in wires{bytes(w,format!("{k:?}").as_bytes());bytes(w,&b);}
}
fn main(){
 let path=match std::env::args().nth(1).as_deref(){Some("A")=>ExperimentPath::A,Some("F")=>ExperimentPath::F,_=>panic!("exact gate A|F")};owner::experiment_begin_capture();
 let stdout=io::stdout();let mut w=io::BufWriter::new(stdout.lock());let mut wire=0;let mut scenes=0;let mut stages=0;
 let ui=registry(false);let mut s=original::OriginalSession::new_experiment(&ui,41,center(CASES[0].center),[19.2,14.001,28.],PAYLOAD,path).unwrap();record(&mut w,&s,&mut wire);let p=s.begin_shift(shift(CASES[0].shift)).unwrap_err();bytes(&mut w,format!("{p:?}").as_bytes());record(&mut w,&s,&mut wire);
 let r=registry(true);for c in CASES[..3].iter().copied(){
  let ob=spawn(c.center);let mut s=original::OriginalSession::new_experiment(&r,c.seed,center(c.center),ob,PAYLOAD,path).unwrap();record(&mut w,&s,&mut wire);scenes+=1; 
  let t=s.begin_shift(shift(c.shift)).unwrap();record(&mut w,&s,&mut wire);
  for _ in 0..3{assert!(s.stage_next(t).unwrap());stages+=1;record(&mut w,&s,&mut wire)}
  s.cancel(t).unwrap();record(&mut w,&s,&mut wire);assert_eq!(s.phase(),original::Phase::Ready); 
  let t=s.begin_shift(shift(c.shift)).unwrap();while s.stage_next(t).unwrap(){stages+=1;record(&mut w,&s,&mut wire)}s.commit(t).unwrap();record(&mut w,&s,&mut wire);scenes+=1;
  let t=s.begin_teleport(center(c.target),spawn(c.target)).unwrap();while s.stage_next(t).unwrap(){stages+=1;record(&mut w,&s,&mut wire)}s.commit(t).unwrap();record(&mut w,&s,&mut wire);scenes+=1;
  bytes(&mut w,format!("{:?}",s.begin_shift(shift([2,0,0])).unwrap_err()).as_bytes());bytes(&mut w,format!("{:?}",s.cancel(t).unwrap_err()).as_bytes());record(&mut w,&s,&mut wire);
  let mut s=original::OriginalSession::new_experiment(&r,c.seed,center(c.center),ob,SMALL,path).unwrap();record(&mut w,&s,&mut wire);
  match s.begin_shift(shift(c.shift)){Ok(t)=>{while s.stage_next(t).unwrap(){stages+=1;record(&mut w,&s,&mut wire)}s.cancel(t).unwrap();},Err(e)=>{assert!(format!("{e:?}").contains("Budget"));bytes(&mut w,format!("{e:?}").as_bytes());}}record(&mut w,&s,&mut wire);
 }
 assert!(owner::experiment_end_capture().is_empty());w.flush().unwrap();eprintln!("PASS {wire} actual complete wire captures / {scenes} committed checkpoints / {stages} stages / UI default, cancellation, refusal, same pose/stamps/owner/budget, exact all raw bytes captured");
}
