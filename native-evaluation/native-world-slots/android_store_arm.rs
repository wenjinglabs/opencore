#![allow(dead_code)]
#[path="slots.rs"]pub mod slots;
#[path="store.rs"]pub mod store;
#[path="android_store.rs"]pub mod android_store;
/// Link-only probe: references APIs to retain actual implementation code
/// and libc syscall dependencies; does no I/O and is not a production ABI.
#[unsafe(no_mangle)]
pub extern "C" fn native_slots_link_probe()->u32{
    use android_store::AndroidStore;
    use std::hint::black_box;
    black_box(AndroidStore::from_trusted_files_dir as fn(_) -> _);
    black_box(AndroidStore::from_parent_fd as fn(_) -> _);
    black_box(AndroidStore::status as fn(_,_,_) -> _);
    black_box(AndroidStore::load as fn(_,_,_) -> _);
    black_box(AndroidStore::create as fn(_,_,_,_) -> _);
    black_box(AndroidStore::save as fn(_,_,_,_) -> _);
    black_box(slots::TypedSlots::new_snapshot as fn(_,_,_) -> _);
    black_box(slots::TypedSlots::migration_snapshot as fn(_,_,_) -> _);
    black_box(slots::TypedSlots::replace as fn(_,_,_) -> _);
    black_box(slots::TypedSlots::into_playable as fn(_) -> _);
    black_box(slots::PlayableTypedWorld::from_snapshot as fn(_,_,_) -> _);
    black_box(slots::PlayableTypedWorld::edit as fn(_,_,_,_,_) -> _);
    black_box(slots::PlayableTypedWorld::save as fn(_) -> _);
    1
}
