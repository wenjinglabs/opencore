#![allow(dead_code)]
#[path="../native-world-slots/slots.rs"]pub mod slots;
pub use slots::manifest;
#[path="../native-mod-crafting/crafting.rs"]pub mod crafting;
#[path="pair.rs"]pub mod pair;
#[path="pair_store.rs"]pub mod pair_store;
/// Test-only link probe keeps actual syscall and codec routes reachable.
#[unsafe(no_mangle)]
pub extern "C" fn pair_store_link_probe()->u32{
    use pair_store::PairStore;
    use std::hint::black_box;
    black_box(PairStore::open_parent as fn(_)->_);
    black_box(PairStore::inspect as fn(_,_,_,_)->_);
    black_box(PairStore::create as fn(_,_,_,_,_)->_);
    black_box(PairStore::update as fn(_,_,_,_,_,_)->_);
    black_box(PairStore::recover_missing as fn(_,_,_,_,_,_)->_);
    black_box(PairStore::discard_staging as fn(_,_,_)->_);
    1
}
