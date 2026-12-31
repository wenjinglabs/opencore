// An ordered tail alone is *not* a dominance certificate.
mod cand { include!(env!("RING_RS")); }
fn main() {
 for room in [2,3,4,16,31,32,63,64,129] {
  let threshold=(2usize*room).max(32);
  // The tiny first key is the enduring historic winner; the rest of the
  // first retention window rises once and then decreases above that tiny key.
  let mut rows=vec![-10000i32];
  rows.extend((1..threshold as i32).rev());
  let mut c=cand::Adaptive::new(room); for &x in &rows {c.push(x);}
  let got=c.finish(); let mut want=rows; want.sort_unstable(); want.truncate(room);
  assert_eq!(got,want,"historic winner lost at K={room}");
 }
}
