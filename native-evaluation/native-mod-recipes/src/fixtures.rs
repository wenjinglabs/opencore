//! Original synthetic package data, no external mods or assets.
use crate::{Pack,Stack,Input,IndexPolicy,RecipeRegistry,fingerprint_hex,register,assemble};
const DEMO:&str=include_str!("../../native-mod-manifest/samples/native-demo.nmod");
pub fn representative_pack()->Pack{
    let mut own=DEMO.to_owned();
    own.push_str("depends\tgarden\t1.2.0\nitem\tnative_demo:rod\t64\tplain\nitem\tnative_demo:panel\t16\tplain\nitem\tnative_demo:frame\t16\tplain\nitem\tnative_demo:bundle\t4\tplain\nitem\tnative_demo:mix\t64\tplain\nitem\tnative_demo:tool\t1\tplain\n");
    let garden="NMOD1\tgarden\t1.2.0\ndepends\tsource_pack\t1.0.0\nitem\tgarden:grain\t16\tplain\n";
    let source="NMOD1\tsource_pack\t1.0.0\nitem\tsource_pack:fiber\t64\tplain\n";
    assemble(&[garden,&own,source]).expect("authored representative NMOD1")
}
pub fn doc(pack:&Pack,owner:&str,rows:&str)->String{format!("NRECIPE1\t{owner}\t{}\n{rows}",fingerprint_hex(pack.fingerprint()))}
pub fn overlay(pack:&Pack)->String{
    doc(pack,"native_demo",&[
        "recipe\tnative_demo:panel_recipe\tshaped2\tnative_demo:panel\t1\tnative_demo:slate_chunk=1\t-\tnative_demo:amber_tile=1\t-",
        "recipe\tnative_demo:frame_recipe\tshaped2\tnative_demo:frame\t1\t-\tnative_demo:slate_chunk=1\t-\tnative_demo:amber_tile=1",
        "recipe\tnative_demo:bundle_recipe\tshaped3\tnative_demo:bundle\t2\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64\tnative_demo:slate_chunk=64",
        "recipe\tnative_demo:mix_recipe\tshapeless\tnative_demo:mix\t3\tgarden:grain=1\tnative_demo:rod=1",
        "recipe\tnative_demo:tool_recipe\tshaped3\tnative_demo:tool\t1\t-\tgarden:grain=2\t-\t-\tnative_demo:slate_chunk=1\t-\t-\t-\t-",
    ].join("\n"))
}
pub fn stack(pack:&Pack,name:&str,count:u8)->Stack{Stack{item:pack.item_by_name(name).expect("synthetic known item"),count}}
pub fn pair_registry<'a>(pack:&'a Pack,overlay:&str)->(RecipeRegistry<'a>,RecipeRegistry<'a>){
    (register(pack,&[overlay],IndexPolicy::ScanOnly).unwrap(),register(pack,&[overlay],IndexPolicy::Indexed).unwrap())
}
#[derive(Clone,Copy)]
pub enum Request{Bag{tokens:[Stack;9],len:u8},Grid{cells:[Option<Stack>;9],width:u8}}
impl Request{
    pub fn input(&self)->Input<'_>{
        match self{Self::Bag{tokens,len}=>Input::Shapeless(&tokens[..*len as usize]),Self::Grid{cells,width}=>Input::Grid{width:*width,cells:&cells[..usize::from(*width).pow(2)]}}
    }
}
pub fn bag(tokens:&[Stack])->Request{
    assert!(!tokens.is_empty()&&tokens.len()<=9);let mut out=[tokens[0];9];out[..tokens.len()].copy_from_slice(tokens);
    Request::Bag{tokens:out,len:tokens.len()as u8}
}
pub fn grid(width:u8,cells:&[Option<Stack>])->Request{
    assert!(matches!(width,2|3)&&cells.len()==usize::from(width).pow(2));let mut out=[None;9];out[..cells.len()].copy_from_slice(cells);Request::Grid{cells:out,width}
}
