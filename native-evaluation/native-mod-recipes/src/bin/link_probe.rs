//! Source-only authored original recipe+atomic inventory full link proof.
use native_mod_recipes::{fixtures,Inventory,MatchPath};
fn main(){
    let p=fixtures::representative_pack();let d=fixtures::overlay(&p);let(a,b)=fixtures::pair_registry(&p,&d);
    let cells=[Some(fixtures::stack(&p,"native_demo:slate_chunk",64));9];
    let request=fixtures::grid(3,&cells);
    let mut x=Inventory::from_slots(&p,&cells).unwrap();let mut y=x.clone();
    let old=x.revision();let c=a.craft(&mut x,request.input(),MatchPath::Scan).unwrap();
    let q=b.craft(&mut y,request.input(),MatchPath::Indexed).unwrap();
    assert_eq!(x,y);assert_eq!(c,q);assert_eq!(c.consumed,576);assert_eq!(c.count,2);assert_eq!(x.revision(),old+1);
    println!("exact original shaped/shapeless atomic recipe link probe ok");
}
