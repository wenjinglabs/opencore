// Host-only count fixture, present solely in separate P DSO.
use std::cell::Cell;
thread_local!{static ENABLE:Cell<bool>=const{Cell::new(false)};static COUNTS:Cell<[u64;6]>=const{Cell::new([0;6])};}
pub(crate) fn event(i:usize){if ENABLE.with(Cell::get){COUNTS.with(|c|{let mut a=c.get();a[i]=a[i].saturating_add(1);c.set(a)})}}
#[unsafe(no_mangle)]pub extern "C" fn fs3_auth_profile_start(){COUNTS.with(|c|c.set([0;6]));ENABLE.with(|e|e.set(true))}
#[unsafe(no_mangle)]pub extern "C" fn fs3_auth_profile_stop(){ENABLE.with(|e|e.set(false))}
#[unsafe(no_mangle)]pub extern "C" fn fs3_auth_profile_count(i:i32)->u64{usize::try_from(i).ok().and_then(|i|COUNTS.with(|c|c.get().get(i).copied())).unwrap_or(0)}
