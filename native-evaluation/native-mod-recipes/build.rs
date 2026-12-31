// Reuse the exact existing inventory implementation inside an isolated
// candidate module so its private plan/pull/put/commit can be extended.
// Rust's include! cannot carry inner module docs; convert only //! comments.
fn main(){
    let root=std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let source=root.join("../native-mod-crafting/crafting.rs");
    println!("cargo:rerun-if-changed={}",source.display());
    let text=std::fs::read_to_string(source).expect("existing original inventory");
    let mut out=String::with_capacity(text.len());
    for piece in text.split_inclusive('\n'){
        if let Some(doc)=piece.strip_prefix("//!"){out.push_str("//");out.push_str(doc);}else{out.push_str(piece);}
    }
    let dir=std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(dir.join("inventory_core.rs"),out).expect("isolated source adapter");
}
