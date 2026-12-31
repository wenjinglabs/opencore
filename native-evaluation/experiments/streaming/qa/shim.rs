use std::collections::{BTreeMap as Map,BTreeSet as Set};
use std::cell::Cell;
type C=(i32,i32);
type K=(i32,i32,i32);
#[derive(Clone, Debug, Default, PartialEq,Eq)]
struct Dirty(Map<C,SectionMask>);
impl Dirty{
fn columns(&self)->impl Iterator<Item=(C,SectionMask)>+'_ {self.0.iter().map(|(c,m)|(*c,*m))}
fn take_column(&mut self,x:i32,z:i32)->Option<SectionMask>{self.0.remove(&(x,z))}
fn insert_column_mask(&mut self,c:C,m:SectionMask){if !m.is_empty(){*self.0.entry(c).or_default()|=m;}}
fn put(&mut self,x:i32,y:usize,z:i32){self.0.entry((x,z)).or_default().insert(y);}
}
#[derive(Clone, Debug, Default, PartialEq,Eq)]
struct World{chunks:Map<C,()>,dirty_light:Set<C>,dirty_sections:Dirty,fail_light:Set<C>,fail_mesh:Set<C>}
#[derive(Clone, Debug, PartialEq,Eq)]
struct MeshSettings{nether:bool,shader_pack_lighting:bool,separate_ao:bool,shader_pack:bool,zoom:bool,blend_radius:bool,smooth_lighting:bool,cutout_leaves:bool,opaque_ice:bool,translucent_layers:bool,leaf_culling:bool}
#[derive(Clone, Debug, PartialEq,Eq)]
enum Job{Light(i32,i32,(),u64,bool),Mesh(i32,i32,i32,(),u64,MeshSettings)}
#[derive(Clone,Debug,Default)]
struct Engine{
workers:usize,lighting:Map<C,u64>,lit:Set<C>,meshing:Map<K,u64>,meshed:Set<C>,waiting:Set<K>,sequence:u64,upload_backlog:usize,light_edit_sequence:u64,light_snapshots:Map<C,u64>,sky_light:bool,center:C,view:i32, jobs:Vec<(Option<C>,u8,Job)>,
nether_shading:bool,shader_pack_lighting:bool,separate_ao:bool,shader_pack:bool,biome_zoom:bool,biome_blend:bool,smooth_lighting:bool,cutout_leaves:bool,opaque_ice:bool,translucent_layers:bool,leaf_culling:bool,dist_calls:Cell<usize>,light_checks:Cell<usize>}
#[derive(Default)]
struct Laps;
impl Laps{fn lap(&self,_:&str){}}
impl Engine{
fn submit(&mut self,at:Option<C>,bias:u8,job:Job){self.jobs.push((at,bias,job));}
fn ranges(&self)->&Self{self}
fn in_view(&self,x:i32,z:i32)->bool{(x-self.center.0).abs().max((z-self.center.1).abs())<=self.view}
fn distance(&self,x:i32,z:i32)->i64{self.dist_calls.set(self.dist_calls.get()+1);self.rank(x,z)}
fn rank(&self,x:i32,z:i32)->i64{i64::from(x-self.center.0).pow(2)+i64::from(z-self.center.1).pow(2)}
fn light_region_ready(&self,w:&World,x:i32,z:i32)->bool{self.light_checks.set(self.light_checks.get()+1);near(x,z).all(|k|w.chunks.contains_key(&k))}
fn light_region(&self,w:&World,x:i32,z:i32)->Option<()>{(!w.fail_light.contains(&(x,z))).then_some(())}
fn region(w:&World,x:i32,z:i32)->Option<()>{(!w.fail_mesh.contains(&(x,z))&&near(x,z).all(|k|w.chunks.contains_key(&k))).then_some(())}
fn settings(&self)->MeshSettings{MeshSettings{nether:self.nether_shading,shader_pack_lighting:self.shader_pack_lighting,separate_ao:self.separate_ao,shader_pack:self.shader_pack,zoom:self.biome_zoom,blend_radius:self.biome_blend,smooth_lighting:self.smooth_lighting,cutout_leaves:self.cutout_leaves,opaque_ice:self.opaque_ice,translucent_layers:self.translucent_layers,leaf_culling:self.leaf_culling}}
}
fn near(x:i32,z:i32)->impl Iterator<Item=C>{(-1..=1).flat_map(move|i|(-1..=1).map(move|j|(x+i,z+j)))}
