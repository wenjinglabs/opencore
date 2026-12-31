// SPDX-License-Identifier: Apache-2.0
// Deliberate compile-fail fixture: the view is live across a world mutation.
#[allow(dead_code,unused_imports)] #[path="../section-world/world.rs"] mod world;
use world::*;
fn main(){
    let id=StateId::from_byte(0).unwrap();
    let mut w=SparseWorld::new(1).unwrap();w.insert_uniform([0;3],id).unwrap();
    let view=w.section_view([0;3]).unwrap().unwrap();
    w.set([1,2,3],id).unwrap();
    println!("{:?}",view.at(0));
}
