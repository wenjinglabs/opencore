// SPDX-License-Identifier: Apache-2.0
//! Actual projection link against original authored Anvil→ATIS path.
use anvil_typed_import::Builtins;
use atis_diagnostic_projection::{View,Neighborhood,DIR,MAX_VERTICES,build,oracle,fixtures::{Case,section}};
fn main(){
    let b=Builtins::new().unwrap();let c=section(&b,[-16,0,16],Case::Stone,3,true);let cv=View::new(&c).unwrap();
    let neighbors=DIR.map(|d|section(&b,[-16+d[0]*16,d[1]*16,16+d[2]*16],Case::Air,4,false));
    let v=neighbors.each_ref().map(|s|View::new(s).unwrap());let n=Neighborhood::new(&cv,v.each_ref().map(Some)).unwrap();
    let mut out=Vec::new();let st=build::<false>(&n,&mut out,MAX_VERTICES).unwrap();assert_eq!(st.known_faces,1536);assert_eq!(oracle::check(&n,&out,st),9216);println!("authored diagnostic link proof");
}
