#!/usr/bin/env python3
"""Execute V3 scan gating and optional census using exact fixed-source methods, logical jobs."""
import hashlib,os,subprocess,sys,tempfile
from pathlib import Path
if len(sys.argv)!=4:raise SystemExit("usage: python3 check_variants.py BASE V3 CENSUS")
data=[]
for name,sha in zip(sys.argv[1:],["313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48","312ccb159b0b1c417d03cbdd29de3a3e5670b56754f9c2a42972d54ea23a42fc","cf333b2551d7903ba0591ee43a221d4fb38633d43477d72014c89a178fa5dda6"]):
 b=Path(name).read_bytes();assert hashlib.sha256(b).hexdigest()==sha;data.append(b.decode())
base,v3,census=data
def block(s,k):
 a=s.index(k);i=s.index("{",a);d=1
 while d:
  i+=1
  if s[i]=="{":d+=1
  if s[i]=="}":d-=1
 return s[a:i+1]
assert v3.count("self.prune_superseded_meshes(true);")==2 and v3.count("self.prune_superseded_meshes(false);")==1
assert "self.mesh_prune_debt.saturating_add(replaced_mesh)" in v3
assert "self.meshing.len() != before" in v3
a=census.index("/// Point-in-time counts from the queued mesh jobs only;")
z=census.index("mod forced_cover;",a)
assert census[:a]+census[z:]==base
assert census.count("try_mesh_queue_snapshot(")==1
assert 'std::sync::Arc::as_ptr(region) as usize' in census[a:z]
assert '.clone(' not in census[a:z] and 'unsafe' not in census[a:z]
# Use existing original testing scaffolding, not previous candidate code.
head=(Path(__file__).parent/"prune_oracle.rs").read_text().split("fn main(){")[0]
head=head.replace("/* QUEUED */",base[base.index("struct Queued {"):base.index("struct Shared {")])
head=head.replace("struct State {shared:", "struct State {mesh_prune_debt:usize,shared:").replace("/* HELPER */",block(v3,"fn take_superseded_meshes(")).replace("/* WRAPPER */",block(v3,"fn prune_superseded_meshes(")).replace("/* RANK */","").replace("/* RELEASE */","")
head+=census[a:z].replace("impl Streaming {","impl State {")
main=r"""
fn fresh()->State{State{mesh_prune_debt:0,shared:Arc::new(Shared{queue:Mutex::new(BinaryHeap::new())}),meshing:HashMap::new()}}
fn main(){
 let mut grid=0;
 for n in [0usize,1,7,8,63,64,65,71,72,73,127,128,129,512,1024]{for debt in [0usize,1,7,8,9,15,16,17,63,64,65,127,128,129,usize::MAX]{for force in [false,true]{
   let mut s=fresh();s.mesh_prune_debt=debt;let r=Arc::new(Region{watched:None});
   for i in 0..n{s.shared.queue.lock().unwrap().push(mk(i as u64+1,0,(0,0,0),i as u64,0,r.clone()));}
   let sweep=force||(debt>=8&&debt>=((n+7)/8));
   s.prune_superseded_meshes(force);
   assert_eq!(s.shared.queue.lock().unwrap().len(),if sweep{0}else{n});
   assert_eq!(s.mesh_prune_debt,if sweep{0}else{debt});grid+=1;
 }}}
 let mut snapshots=0;let mut rows=0;
 for seed in 1..=4096u64{
   let mut r=seed;let mut s=fresh();
   let regs=(0..8).map(|_|Arc::new(Region{watched:None})).collect::<Vec<_>>();let mut oracle=Vec::new();
   for i in 0..rng(&mut r)%40{
    let k=((rng(&mut r)%3)as i32,(rng(&mut r)%3)as i32,(rng(&mut r)%3)as i32);
    let id=rng(&mut r)as usize%8;let t=if rng(&mut r)%4==0{1}else{0};
    if t==0{oracle.push((k,i,id));s.meshing.insert(k,i);}
    s.shared.queue.lock().unwrap().push(mk(i,t,k,i,3,regs[id].clone()));
   }
   if seed%5==0{s.meshing.clear();}
   let before=regs.iter().map(Arc::strong_count).collect::<Vec<_>>();let q=s.try_mesh_queue_snapshot().unwrap();
   assert_eq!(q.jobs,oracle.len());
   assert_eq!(q.section_keys,oracle.iter().map(|r|r.0).collect::<HashSet<_>>().len());
   assert_eq!(q.regions,oracle.iter().map(|r|r.2).collect::<HashSet<_>>().len());
   assert_eq!(q.stale_epochs,oracle.iter().filter(|r|s.meshing.get(&r.0)!=Some(&r.1)).count());
   assert_eq!(before,regs.iter().map(Arc::strong_count).collect::<Vec<_>>());
   let held=s.shared.queue.lock().unwrap();assert!(s.try_mesh_queue_snapshot().is_none());drop(held);snapshots+=1;rows+=q.jobs;
 }
 println!("V3 {grid} threshold/force/overflow-endpoint states passed; optional census {snapshots} registry-identity oracles, {rows} mesh rows, same number busy returns, no extra retained Arc");
}
"""
with tempfile.TemporaryDirectory() as d:
 p=Path(d)/"main.rs";p.write_text(head+main);exe=Path(d)/"test"
 subprocess.run([os.getenv("RUSTC","rustc"),"--edition=2024","-C","opt-level=2","-A","dead_code",str(p),"-o",str(exe)],check=True);subprocess.run([str(exe)],check=True)
