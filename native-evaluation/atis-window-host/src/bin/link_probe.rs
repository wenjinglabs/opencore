//! Authored synthetic full region/inflate/NBT/ATIS/read-only route link proof.
fn main(){
    let builtins=anvil_typed_import::Builtins::new().unwrap();
    let result=atis_window_host::fixtures::route(std::hint::black_box(&builtins)).unwrap();
    assert!(result.signed_seam&&result.unknown_barrier&&result.rejected_late&&result.retained_generation);
    println!("bounded exact ATIS signed read-only route link probe ok");
}
