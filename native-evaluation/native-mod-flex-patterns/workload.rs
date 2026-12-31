//! Original authored package/shape and exact query workloads.
use flex_recipes::*;
#[derive(Clone,Copy)]pub struct Case{pub name:&'static str,pub count:usize,pub mode:u8}
pub const CASES:[Case;6]=[
 Case{name:"single1",count:1,mode:0},Case{name:"asym8",count:8,mode:1},Case{name:"single64",count:64,mode:0},Case{name:"asym48",count:48,mode:1},Case{name:"mixed36",count:36,mode:2},Case{name:"exact3x3_48",count:48,mode:3},
];
#[derive(Clone)]struct Spec{owner:usize,name:String,output:String,primary:String,w:u8,h:u8,cells:Vec<Option<(String,u8)>>,grids:u8,reflect:bool}
pub struct Setup{pub pack:Pack,specs:Vec<Spec>,exact:Vec<String>}
fn owner(i:usize)->&'static str{if i==0{"a"}else{"b"}}
fn item(i:usize,k:&str)->String{format!("{}:{k}",owner(i))}
fn spec(i:usize,n:usize,mode:u8)->Spec{let own=usize::from(i>=n.div_ceil(2));let primary=item(own,&format!("i{i:03}"));let common=item(own,"c");let name=item(own,&format!("r{i:03}"));let output=item(own,"o");let t=|v:&str,count:u8|Some((v.to_owned(),count));
 let kind=match mode{0=>0,1=>1,2=>i%6,3=>5,_=>unreachable!()};let(w,h,cells,grids,reflect)=match kind{
 0=>(1,1,vec![t(&primary,1)],3,true),
 1=>(2,1,vec![t(&primary,1),t(&common,2)],3,true),
 2=>(2,2,vec![t(&primary,1),None,t(&common,1),t(&common,2)],3,true),
 3=>(3,1,vec![t(&primary,1),t(&common,1),t(&common,2)],FLEX_GRID3,true),
 4=>(2,1,vec![t(&primary,1),t(&common,3)],FLEX_GRID3,false),
 _=>(3,3,vec![t(&primary,1),t(&common,1),t(&common,2),None,t(&common,1),None,t(&common,2),t(&common,1),t(&common,1)],FLEX_GRID3,false),
 };Spec{owner:own,name,output,primary,w,h,cells,grids,reflect}}
pub fn setup(c:Case)->Setup{let specs:Vec<_>=(0..c.count).map(|i|spec(i,c.count,c.mode)).collect();let package=|o:usize|{let n=owner(o);let mut s=format!("NMOD1\t{n}\t1.0.0\nitem\t{n}:c\t64\tplain\nitem\t{n}:junk\t64\tplain\nitem\t{n}:o\t16\tplain\n");for x in specs.iter().filter(|x|x.owner==o){s.push_str(&format!("item\t{}\t64\tplain\n",x.primary))}s};let a=package(0);let b=package(1);let pack=assemble(&[&a,&b]).unwrap();let mut exact=vec![];
 for o in 0..2{if let Some(x)=specs.iter().find(|x|x.owner==o){exact.push(fixtures::doc(&pack,owner(o),&format!("recipe\t{}:exact\tshapeless\t{}\t1\t{}=2",owner(o),x.output,x.primary)))}
 }Setup{pack,specs,exact}}
impl Setup{
 pub fn with_docs<'a,T>(&'a self,f:impl FnOnce(&'a Pack,&[&str],&[FlexibleDocument<'_>])->T)->T{
  let cells:Vec<Vec<Option<Ingredient<'_>>>>=self.specs.iter().map(|s|s.cells.iter().map(|c|c.as_ref().map(|(n,c)|Ingredient{name:n,count:*c})).collect()).collect();
  let rules:Vec<_>=self.specs.iter().zip(&cells).map(|(s,v)|FlexibleRecipe{name:&s.name,output:Ingredient{name:&s.output,count:1},width:s.w,height:s.h,cells:v,grids:s.grids,trim:false,reflect:s.reflect}).collect();
  let mut docs=vec![];let cut=self.specs.partition_point(|s|s.owner==0);if cut>0{docs.push(FlexibleDocument{owner:"a",pack_fingerprint:self.pack.fingerprint(),recipes:&rules[..cut]})}if cut<rules.len(){docs.push(FlexibleDocument{owner:"b",pack_fingerprint:self.pack.fingerprint(),recipes:&rules[cut..]})}
  let exact:Vec<_>=self.exact.iter().map(String::as_str).collect();f(&self.pack,&exact,&docs)
 }
}
#[derive(Clone)]pub struct Q{pub cells:[Option<Stack>;9],pub width:u8,pub bag:Option<Stack>,pub expected:Option<Expected>}
#[derive(Clone)]pub struct Expected{pub name:String,pub output:BoundItem,pub count:u8,pub consumed:u16}
impl Q{pub fn input(&self)->Input<'_>{match &self.bag{Some(s)=>Input::Shapeless(std::slice::from_ref(s)),None=>Input::Grid{width:self.width,cells:&self.cells[..usize::from(self.width).pow(2)]}}}}
pub fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
/// Independent explicit placements from authored shape coordinates (no
/// normalized keys or compiler-variant reconstruction). Duplicate same
/// mirror layout harmless in query population, separate true registry count.
pub fn queries(s:&Setup,n:usize,mode:&str)->Vec<Q>{let mut all=vec![];
 for spec in &s.specs{let consumed:u16=spec.cells.iter().flatten().map(|(_,n)|u16::from(*n)).sum();let expected=Expected{name:spec.name.clone(),output:s.pack.item_by_name(&spec.output).unwrap(),count:1,consumed};
  for g in [2u8,3]{let mask=if g==2{FLEX_GRID2}else{FLEX_GRID3};if spec.grids&mask==0{continue}for y in 0..=g-spec.h{for x in 0..=g-spec.w{for flip in [false,true]{if flip&&!spec.reflect{continue}let mut cells=[None;9];for sy in 0..spec.h{for sx in 0..spec.w{let sr=if flip{spec.w-1-sx}else{sx};let v=&spec.cells[(sy*spec.w+sr)as usize];cells[((y+sy)*g+x+sx)as usize]=v.as_ref().map(|(name,count)|fixtures::stack(&s.pack,name,*count));}}
    all.push(Q{cells,width:g,bag:None,expected:Some(expected.clone())});
  }}}}
 }
 let mut exact=vec![];for o in 0..2{if let Some(spec)=s.specs.iter().find(|s|s.owner==o){exact.push(Q{cells:[None;9],width:0,bag:Some(fixtures::stack(&s.pack,&spec.primary,2)),expected:Some(Expected{name:item(o,"exact"),output:s.pack.item_by_name(&spec.output).unwrap(),count:1,consumed:2})});}}
 let mut h=0x642b917a41u64;let mut out=Vec::with_capacity(n);for i in 0..n{let idx=if mode=="local"{i%all.len().min(8)}else{(rng(&mut h)as usize)%all.len()};let mut q=all[idx].clone();
   if mode=="mixed"&&i%7==0{q=exact[i%exact.len()].clone()}else if mode=="mixed"&&i%3==0{let j=q.cells.iter().position(|x|x.is_some()).unwrap();let raw=q.cells[j].unwrap();let name=&s.pack.item(raw.item).unwrap().name;let o=usize::from(name.starts_with("b:"));q.cells[j]=Some(fixtures::stack(&s.pack,&item(o,"junk"),1));q.expected=None;}
   out.push(q);
 }out}
pub trait Lookup{fn lookup(&self,input:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>;}
impl Lookup for ExpandedRegistry<'_>{fn lookup(&self,input:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>{self.match_input(input,path)}}
impl Lookup for CompactRegistry<'_>{fn lookup(&self,input:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>{self.match_input(input,path)}}
pub fn digest(mut h:u64,x:u64)->u64{h^=x;h.wrapping_mul(0x100000001b3)}
pub fn execute(r:&impl Lookup,qs:&[Q],path:MatchPath)->(usize,u64){let mut hits=0;let mut h=0xcbf29ce484222325;for q in qs{let got=r.lookup(q.input(),path).unwrap();match(&q.expected,got){(None,None)=>h=digest(h,u64::MAX),(Some(e),Some(m))=>{assert_eq!(m.name,e.name);assert_eq!(m.output,e.output);assert_eq!(m.output_count,e.count);assert_eq!(m.consumed,e.consumed);hits+=1;h=digest(h,u64::from(m.output.id().raw())<<32|u64::from(m.consumed)<<8|u64::from(m.output_count));},_=>panic!("exact fixture mismatch")}}
 (hits,h)}
pub fn expected(qs:&[Q])->(usize,u64){let mut hits=0;let mut h=0xcbf29ce484222325;for q in qs{if let Some(e)=&q.expected{hits+=1;h=digest(h,u64::from(e.output.id().raw())<<32|u64::from(e.consumed)<<8|u64::from(e.count))}else{h=digest(h,u64::MAX)}}(hits,h)}
