#!/usr/bin/env python3
"""Generate from exact actual selected .25 Core source. Profile-only or interior-candidate."""
from pathlib import Path
import hashlib,sys,subprocess,difflib,importlib.util
H=Path(__file__).resolve().parent;P=H.parent/'scene3-transient-upload-study'
assert hashlib.sha256((P/'prepare.py').read_bytes()).hexdigest()=='af0408ab46651c8ecdab9cb81cb7dc81ce8b8206b5166628ef096f4c2f279557'
spec=importlib.util.spec_from_file_location("exact_core_transient_prepare",P/"prepare.py");pin=importlib.util.module_from_spec(spec);spec.loader.exec_module(pin)
closure,sha,once,req=pin.closure,pin.sha,pin.once,pin.req
MESH='d5feb983b407fcedab716267a2179ca604baf345a876d8e19f418674c926dcf4'
PROFILE='''
#[repr(C)]struct MeshProfileTimespec{sec:std::ffi::c_long,nsec:std::ffi::c_long}
unsafe extern "C"{#[link_name="clock_gettime"]fn mesh_profile_clock_gettime(id:std::ffi::c_int,t:*mut MeshProfileTimespec)->std::ffi::c_int;}
fn mesh_profile_cpu()->u64{let mut t=MeshProfileTimespec{sec:0,nsec:0};assert_eq!(unsafe{mesh_profile_clock_gettime(3,&mut t)},0);(t.sec as u64)*1_000_000_000+t.nsec as u64}
fn mesh_profile_counts(c:&[u16;4096],p:&Palette,st:Stats,full:u64,emit:u64,site:&str){
 let(mut air,mut unsupported,mut interior,mut border,mut all_same,mut all_opaque)=(0u32,0u32,0u32,0u32,0u32,0u32);
 for(i,&raw)in c.iter().enumerate(){match p.classify(raw){0=>air+=1,UNSUP=>unsupported+=1,1..=7=>{let x=i%16;let y=i/256;let z=(i/16)%16;if x>0&&x<15&&y>0&&y<15&&z>0&&z<15{interior+=1;let n=[c[i+1],c[i-1],c[i+256],c[i-256],c[i+16],c[i-16]];if n.iter().all(|&v|v==raw){all_same+=1;}if n.iter().all(|&v|(1..=7).contains(&p.classify(v))){all_opaque+=1;}}else{border+=1}},_=>panic!("bad mesh profile class")}}
 let solid=interior+border;assert_eq!(air+unsupported+solid,4096);assert_eq!(unsupported,st.unsupported_cells);
 let occluded=solid*6-st.known_faces-st.deferred_faces;
 eprintln!("MESH_PROFILE,{site},{full},{emit},{air},{unsupported},{interior},{border},{},{},{occluded},{all_same},{all_opaque}",st.known_faces,st.deferred_faces);
}
'''
def profile(s):
 s=once(s,'pub fn build(o:&PayloadOwner', '#[track_caller]\npub fn build(o:&PayloadOwner')
 s=once(s,'    out.clear();\n    if limit>MAX_SECTION_VERTICES', '    let profile_start=mesh_profile_cpu();\n    out.clear();\n    if limit>MAX_SECTION_VERTICES')
 s=once(s,'    let result=match path{','    let profile_emit=mesh_profile_cpu();\n    let result=match path{')
 s=once(s,'    if result.is_err(){out.clear()}result', '''    let profile_end=mesh_profile_cpu();
    if path==Path::Indexed{if let Ok(st)=result{let site=std::panic::Location::caller().file().rsplit('/').next().unwrap_or("unknown");mesh_profile_counts(c,p,st,profile_end-profile_start,profile_end-profile_emit,site);}}
    if result.is_err(){out.clear()}result''')
 return s+PROFILE

def candidate(s):
 # Candidate source supplied only after observing actual geometry profile.
 extension=(H/'interior.rs').read_text();s=once(s,'Path::Indexed=>emit(p,out,limit,|i|p.classify(c[i]),|i,x,y,z,f|raw_indexed(c,ns,i,x,y,z,f).map_or(MISSING,|raw|p.classify(raw))),','Path::Indexed=>emit_interior(p,out,limit,c,ns),');return s+'\n'+extension

def main():
 req(len(sys.argv)==4 and sys.argv[3]in('profile','candidate'),'usage: prepare.py EXACT_FINAL_CORE/source NEW_SCRATCH profile|candidate')
 root=Path(sys.argv[1]).resolve();out=Path(sys.argv[2]).resolve();mode=sys.argv[3];req(not out.is_relative_to(H.parents[1])and not out.exists(),'fresh scratch only');ne=closure(root);out.mkdir(parents=True)
 for name,sub in [('d224','multi-y-editable-jni'),('f256','multi-y-finite-jni')]:
  if mode=='profile' and name=='d224':continue
  q=out/name;q.mkdir();gen=q/'generated';subprocess.run([sys.executable,'-B',str(ne/sub/'prepare.py'),str(gen)],check=True)
  p=gen/'mesh3.rs';req(sha(p)==MESH,'exact generated mesh3 pin');before={str(x.relative_to(gen)):sha(x)for x in gen.rglob('*')if x.is_file()}
  old=p.read_text();s=(profile if mode=='profile'else candidate)(old);p.write_text(s)
  after={str(x.relative_to(gen)):sha(x)for x in gen.rglob('*')if x.is_file()};req(before.keys()==after.keys()and {k for k in before if before[k]!=after[k]}=={'mesh3.rs'},'generated mesh3 only')
  (q/'mesh.patch').write_text(''.join(difflib.unified_diff(old.splitlines(True),s.splitlines(True),fromfile='mesh3.rs original',tofile='mesh3.rs '+mode)))
  print(name,mode,sha(p),flush=True)
if __name__=='__main__':main()
