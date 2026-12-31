#!/usr/bin/env python3
"""Modify only CLI entry/transport/clock error checks of verified prior harnesses."""
from pathlib import Path
import hashlib
import sys
p=Path(__file__).resolve().parent
g=p/'pinned'
out=p/'src'
def read(f, digest):
    data=f.read_bytes()
    if hashlib.sha256(data).hexdigest()!=digest: raise RuntimeError("digest mismatch: "+str(f))
    return data.decode()
def replace(s,a,b):
    if s.count(a)!=1: raise RuntimeError("ambiguous adaptation: "+a[:60])
    return s.replace(a,b)
# Provenance-pinned generated sources are already checked by the upstream prepare scripts.
pad=read(g/'padding/probe.rs',"99ee31e6480b717b6fae1142f5f1b9aae1290ca934ff040f2b14e602b19baca9")
pad=pad[:pad.index("fn main(){")]
pad=replace(pad,'fn report(profile:&str){','pub fn report(profile:&str)->String{')
pad=replace(pad,'    println!("{{\\"schema_version\\":1,','    format!("{{\\"schema_version\\":1,')
pad=replace(pad,'cases*8000);','cases*8000)')
pad=replace(pad,'t.sec as u64*1000000000+t.nsec as u64','assert!(t.sec>=0&&(0..1_000_000_000).contains(&t.nsec)); (t.sec as u64).checked_mul(1_000_000_000).and_then(|s|s.checked_add(t.nsec as u64)).expect("thread clock range")')
pad=replace(pad,'clock()-start','clock().checked_sub(start).filter(|&n|n>0).expect("thread clock duration")')
for name in ['after','before','chunk','paletted','storage']:
    pad=replace(pad,'mod '+name+';', '#[path="../pinned/padding/'+name+'.rs"] mod '+name+';')
(out/'padding.rs').write_text(pad)
sides=read(g/'sides.rs','c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf')
sides=sides[:sides.index("fn main(){")]
sides=replace(sides,'fn oracle(){','fn oracle()->(u64,u64){')
sides=replace(sides,'  println!("oracle,mask_triples,{count},view_and_every_triples,{geometric}");','  (count,geometric)')
a=sides.index('fn bench() {'); b=sides.index('    let orders=',a)
sides=sides[:a]+'fn bench(cycles:usize,triples:usize)->String {\n    assert!(cycles>0&&triples>0&&triples%6==0);\n    use std::fmt::Write; let mut csv=String::new();\n'+sides[b:]
sides=replace(sides,'    println!("case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum");','    csv.push_str("case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum\\n");')
sides=replace(sides,'            println!("{},{round},{name},{},{},{},{},{:016x},{calls},{fixture_checksum:016x}",p.name,RECORDS*cycles,result[0].0,result[1].0,result[2].0,result[0].1);','            assert!(result.iter().all(|&(ns,_)| ns>0));\n            writeln!(csv,"{},{round},{name},{},{},{},{},{:016x},{calls},{fixture_checksum:016x}",p.name,RECORDS*cycles,result[0].0,result[1].0,result[2].0,result[0].1).unwrap();')
assert sides.endswith('    }\n}\n')
sides=sides[:-2]+'    csv\n}\n'
sides=replace(sides,'(t.sec as u64)*1_000_000_000+t.ns as u64','assert!(t.sec>=0&&(0..1_000_000_000).contains(&t.ns)); (t.sec as u64).checked_mul(1_000_000_000).and_then(|s|s.checked_add(t.ns as u64)).expect("thread clock range")')
sides=replace(sides,'(now()-start,sum)','(now().checked_sub(start).filter(|&n|n>0).expect("thread clock duration"),sum)')
sides+='''
pub fn report(profile:&str)->String {
    let (cycles,rounds)=match profile {"quick"=>(16,6),"full"=>(256,24),_=>unreachable!()};
    let started=std::time::Instant::now();
    let (mask,view)=oracle();
    let csv=bench(cycles,rounds);
    assert!(csv.bytes().all(|c| c.is_ascii_alphanumeric() || b"_,\\n".contains(&c)));
    let (mixed,elapsed)=(PROFILES.len()*RECORDS, started.elapsed().as_millis());
    let escaped=csv.replace('\\n',"\\\\n");
    format!("{{\\"schema_version\\":1,\\"status\\":\\"ok\\",\\"kind\\":\\"standalone_sides_cpu\\",\\"target_arch\\":\\"{}\\",\\"target_os\\":\\"{}\\",\\"profile\\":\\"{profile}\\",\\"clock\\":\\"thread_cpu_ns\\",\\"upstream\\":\\"97dd36553a67cbd7af3038603464f7725b9efaa0\\",\\"harness_sha256\\":\\"c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf\\",\\"elapsed_wall_ms\\":{elapsed},\\"oracle\\":{{\\"mask_triples\\":{mask},\\"view_and_every_triples\\":{view},\\"mixed_fixture_triples\\":{mixed}}},\\"csv\\":\\"{escaped}\\"}}",std::env::consts::ARCH,std::env::consts::OS)
}
'''
(out/'sides.rs').write_text(sides)
