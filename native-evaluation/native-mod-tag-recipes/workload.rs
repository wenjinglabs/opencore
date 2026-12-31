//! Original synthetic native pack/tag workload; independent authored choices.
use tag_recipes::*;
#[derive(Clone,Copy)]pub struct Case{pub name:&'static str,pub rules:usize,pub kind:u8}
pub const CASES:[Case;5]=[
 Case{name:"small",rules:1,kind:0},
 Case{name:"shared_product",rules:48,kind:1},
 Case{name:"wide_max",rules:8,kind:2},
 Case{name:"overlap_anchor",rules:64,kind:3},
 Case{name:"exactish",rules:64,kind:4},
];
#[derive(Clone)]struct Tag{name:String,members:Vec<String>}
#[derive(Clone)]enum Choice{Exact(String),Tag(usize)}
#[derive(Clone)]struct Slot{choice:Choice,count:u8}
#[derive(Clone)]struct Spec{owner:usize,name:String,output:String,kind:u8,cells:Vec<Option<Slot>>}
pub struct Setup{pub pack:Pack,tags:[Vec<Tag>;2],specs:Vec<Spec>,exact:Vec<String>}
fn owner(i:usize)->&'static str{if i==0{"a"}else{"b"}}
fn item(i:usize,s:&str)->String{format!("{}:{s}",owner(i))}
fn add_tag(tags:&mut Vec<Tag>,o:usize,name:&str,n:usize)->usize{let index=tags.len();tags.push(Tag{name:item(o,name),members:(0..n).map(|i|item(o,&format!("{name}_{i:02}"))).collect()});index}
fn choice(n:String,c:u8)->Option<Slot>{Some(Slot{choice:Choice::Exact(n),count:c})}
fn tag(n:usize,c:u8)->Option<Slot>{Some(Slot{choice:Choice::Tag(n),count:c})}
pub fn setup(c:Case)->Setup{
 let mut tags:[Vec<Tag>;2]=[vec![],vec![]];let mut specs=vec![];
 for i in 0..c.rules{
   let o=usize::from(i>=c.rules.div_ceil(2));let tags_o=&mut tags[o];
   let name=item(o,&format!("r{i:03}"));let output=item(o,"o");let exact=item(o,&format!("i{i:03}"));let common=item(o,"anchor");
   let(kind,cells)=match c.kind{
    0=>{let a=add_tag(tags_o,o,"x",2);let b=add_tag(tags_o,o,"y",2);(0,vec![tag(a,1),tag(b,2)])}
    1=>{if tags_o.is_empty(){add_tag(tags_o,o,"x",4);add_tag(tags_o,o,"y",4);}let z=if i%2==0{(0,vec![choice(exact,1),tag(0,1),tag(1,2)])}else{(2,vec![choice(exact,1),tag(0,1),None,tag(1,2)])};z}
    2=>{let a=add_tag(tags_o,o,&format!("x{i:03}"),16);let b=add_tag(tags_o,o,&format!("y{i:03}"),8);if i%2==0{(0,vec![tag(a,1),tag(b,2)])}else{(2,vec![tag(a,1),None,None,tag(b,2)])}}
    3=>{let t=add_tag(tags_o,o,&format!("x{i:03}"),4);if i%2==0{(0,vec![choice(common,1),tag(t,2)])}else{(2,vec![choice(common,1),tag(t,2),None,None])}}
    4=>{let t=add_tag(tags_o,o,&format!("x{i:03}"),1);(2,vec![choice(exact,1),None,None,tag(t,1)])}
    _=>unreachable!()
   };
   specs.push(Spec{owner:o,name,output,kind,cells});
 }
 let mut packages=vec![];
 for o in 0..2{let name=owner(o);let mut items=std::collections::BTreeSet::new();for x in ["o","anchor","junk","old"]{items.insert(item(o,x));}
    for t in &tags[o]{for v in &t.members{items.insert(v.clone());}}
    for spec in specs.iter().filter(|s|s.owner==o){for slot in spec.cells.iter().flatten(){if let Choice::Exact(n)=&slot.choice{items.insert(n.clone());}}}
    let mut d=format!("NMOD1\t{name}\t1.0.0");for n in items{d.push_str(&format!("\nitem\t{n}\t64\tplain"))}packages.push(d);
 }
 let refs:Vec<_>=packages.iter().map(String::as_str).collect();let pack=assemble(&refs).unwrap();
 let mut exact=vec![];
 if c.kind!=2{for o in 0..2{exact.push(fixtures::doc(&pack,owner(o),&format!("recipe\t{}:old_recipe\tshapeless\t{}:o\t1\t{}:old=1",owner(o),owner(o),owner(o))))}}
 Setup{pack,tags,specs,exact}
}
impl Setup{
 pub fn with_docs<'a,T>(&'a self,f:impl FnOnce(&'a Pack,&[&str],&[AlternativeDocument<'_>])->T)->T{
    let members:[Vec<Vec<&str>>;2]=std::array::from_fn(|o|self.tags[o].iter().map(|t|t.members.iter().map(String::as_str).collect()).collect());
    let tags:[Vec<ItemTag<'_>>;2]=std::array::from_fn(|o|self.tags[o].iter().zip(&members[o]).map(|(t,m)|ItemTag{name:&t.name,members:m}).collect());
    let atoms:Vec<Vec<Option<AlternativeIngredient<'_>>>>=self.specs.iter().map(|s|s.cells.iter().map(|slot|slot.as_ref().map(|a|AlternativeIngredient{choice:match &a.choice{Choice::Exact(n)=>IngredientChoice::Item(n),Choice::Tag(i)=>IngredientChoice::Tag(&self.tags[s.owner][*i].name)},count:a.count})).collect()).collect();
    let bags:Vec<Vec<AlternativeIngredient<'_>>>=atoms.iter().map(|v|v.iter().copied().flatten().collect()).collect();
    let recipes:Vec<_>=self.specs.iter().zip(&atoms).zip(&bags).map(|((s,a),b)|AlternativeRecipe{name:&s.name,output:&s.output,output_count:1,input:if s.kind==0{AlternativeInput::Shapeless(b)}else{AlternativeInput::Grid{width:s.kind,cells:a}}}).collect();
    let cut=self.specs.partition_point(|s|s.owner==0);let mut docs=vec![];if cut>0{docs.push(AlternativeDocument{owner:"a",pack_fingerprint:self.pack.fingerprint(),tags:&tags[0],recipes:&recipes[..cut]})}if cut<recipes.len(){docs.push(AlternativeDocument{owner:"b",pack_fingerprint:self.pack.fingerprint(),tags:&tags[1],recipes:&recipes[cut..]})}
    let exact:Vec<_>=self.exact.iter().map(String::as_str).collect();f(&self.pack,&exact,&docs)
 }
}
#[derive(Clone)]pub struct Expected{pub name:String,pub output:BoundItem,pub count:u8,pub consumed:u16}
#[derive(Clone)]pub enum Request{Bag(Vec<Stack>),Grid{width:u8,cells:[Option<Stack>;9]}}
#[derive(Clone)]pub struct Q{pub request:Request,pub expected:Option<Expected>}
impl Q{pub fn input(&self)->Input<'_>{match &self.request{Request::Bag(v)=>Input::Shapeless(v),Request::Grid{width,cells}=>Input::Grid{width:*width,cells:&cells[..usize::from(*width).pow(2)]}}}}
pub fn rng(h:&mut u64)->u64{*h=h.wrapping_mul(6364136223846793005).wrapping_add(1);*h^(*h>>31)}
pub const QUERIES:usize=8192;
pub fn queries(s:&Setup,n:usize,mode:&str)->Vec<Q>{
 let mut h=0x72382addeu64;let mut out=Vec::with_capacity(n);
 for j in 0..n{
   let spec=&s.specs[if mode=="local"{j%s.specs.len().min(2)}else{(rng(&mut h)as usize)%s.specs.len()}];
   let chosen:Vec<_>=spec.cells.iter().map(|slot|slot.as_ref().map(|a|{let name=match &a.choice{Choice::Exact(n)=>n,Choice::Tag(i)=>{let t=&s.tags[spec.owner][*i];&t.members[(rng(&mut h)as usize)%t.members.len()]}};fixtures::stack(&s.pack,name,a.count)})).collect();
   let consumed=chosen.iter().flatten().map(|x|u16::from(x.count)).sum();
   let expected=Expected{name:spec.name.clone(),output:s.pack.item_by_name(&spec.output).unwrap(),count:1,consumed};
   let request=if spec.kind==0{let mut v:Vec<_>=chosen.into_iter().flatten().collect();if j%2==0{v.reverse()}Request::Bag(v)}else{let mut cells=[None;9];cells[..chosen.len()].copy_from_slice(&chosen);Request::Grid{width:spec.kind,cells}};
   let mut q=Q{request,expected:Some(expected)};
   if mode=="mixed"&&j%7==0&&!s.exact.is_empty(){let o=spec.owner;q=Q{request:Request::Bag(vec![fixtures::stack(&s.pack,&item(o,"old"),1)]),expected:Some(Expected{name:item(o,"old_recipe"),output:s.pack.item_by_name(&item(o,"o")).unwrap(),count:1,consumed:1})}}
   else if mode=="mixed"&&j%3==0{
       let junk=fixtures::stack(&s.pack,&item(spec.owner,"junk"),1);
       // Replace last occupied atom, retaining common anchor to exercise
       // adversarial overlapping candidate lists.
       match &mut q.request{Request::Bag(v)=>{let at=if j%2==0{0}else{v.len()-1};v[at]=junk},Request::Grid{cells,..}=>{let i=cells.iter().rposition(Option::is_some).unwrap();cells[i]=Some(junk)}}q.expected=None;
   }
   out.push(q)
 }out
}
pub trait Lookup{fn lookup(&self,q:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>;}
impl Lookup for ExpandedAlternatives<'_>{fn lookup(&self,q:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>{self.match_input(q,path)}}
impl Lookup for CompactAlternatives<'_>{fn lookup(&self,q:Input<'_>,path:MatchPath)->Result<Option<Match<'_>>,Error>{self.match_input(q,path)}}
pub fn fold(h:u64,x:u64)->u64{(h^x).wrapping_mul(0x100000001b3)}
fn token(e:&Expected)->u64{u64::from(e.output.id().raw())<<32|u64::from(e.consumed)<<8|u64::from(e.count)}
pub fn execute(r:&impl Lookup,qs:&[Q],path:MatchPath)->(usize,u64){let(mut hits,mut h)=(0,0xcbf29ce484222325);for q in qs{let got=r.lookup(q.input(),path).unwrap();match(&q.expected,got){(None,None)=>h=fold(h,u64::MAX),(Some(e),Some(m))=>{assert_eq!(m.name,e.name);assert_eq!(m.output,e.output);assert_eq!(m.output_count,e.count);assert_eq!(m.consumed,e.consumed);hits+=1;h=fold(h,token(e));for b in m.name.bytes(){h=fold(h,b as u64);}},_=>panic!("authored independent fixture differs")}}(hits,h)}
pub fn expected(qs:&[Q])->(usize,u64){let(mut hits,mut h)=(0,0xcbf29ce484222325);for q in qs{if let Some(e)=&q.expected{hits+=1;h=fold(h,token(e));for b in e.name.bytes(){h=fold(h,b as u64)}}else{h=fold(h,u64::MAX)}}(hits,h)}
