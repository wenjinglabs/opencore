// SPDX-License-Identifier: Apache-2.0
#[allow(dead_code)]#[path="manifest.rs"]mod manifest;
use manifest::*;
use std::{hint::black_box,time::Instant};
#[repr(C)]struct Ts{sec:i64,ns:i64}
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Ts)->i32;}
fn cpu()->u64{let mut t=Ts{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u64*1000000000+t.ns as u64}
fn medium()->Vec<String>{
    let mut ps=Vec::new();
    for n in 0..16{
        let owner=format!("p{n:02}");let mut p=format!("NMOD1\t{owner}\t1.0.0\n");
        if n>0{p.push_str(&format!("depends\tp{:02}\t1.0.0\n",n-1));}
        for j in 0..32{
            p.push_str(&format!("block\t{owner}:b{j:02}\tstorage_only\nstate\t{owner}:b{j:02}\tfinish=matte\nitem\t{owner}:i{j:02}\t64\tplain\nitem\t{owner}:o{j:02}\t64\tblock_state\t{owner}:b{j:02}\tfinish=matte\nrecipe\t{owner}:r{j:02}\tshapeless\t{owner}:o{j:02}\t1\t{owner}:i{j:02}=2\n"));
        }ps.push(p);
    }ps
}
fn max_states()->Vec<String>{
    let mut ps=Vec::new();
    for n in 0..8{
        let owner=format!("q{n:02}");let mut p=format!("NMOD1\t{owner}\t1.0.0\nblock\t{owner}:block\tstorage_only\n");
        for j in 0..512{p.push_str(&format!("state\t{owner}:block\tvariant={j}\n"));}
        ps.push(p);
    }ps
}
fn main(){
    println!("case,round,operations,cpu_ns,wall_ns,packages,states,items,recipes,digest");
    for (name,inputs,reps)in [("sample_assemble",vec![include_str!("samples/native-demo.nmod").to_owned()],128),
        ("512_recipe_assemble",medium(),8),("4096_state_assemble",max_states(),8)]{
        let refs:Vec<_>=inputs.iter().map(String::as_str).collect();let expected=assemble(&refs).unwrap();
        let fp=expected.fingerprint();let meta=(refs.len(),expected.registry().len(),expected.items().len(),expected.recipes().len());
        for r in 0..18{
            let(mut digest,t,wall)=(0u64,cpu(),Instant::now());
            for _ in 0..reps{
                let pack=assemble(black_box(&refs)).unwrap();let got=pack.fingerprint();assert_eq!(got,fp);
                digest=digest.wrapping_add(u64::from_le_bytes(got[..8].try_into().unwrap()));
            }
            println!("{name},{r},{reps},{},{},{},{},{},{},{}",cpu()-t,wall.elapsed().as_nanos(),meta.0,meta.1,meta.2,meta.3,digest);
        }
    }
    let inputs=medium();let refs:Vec<_>=inputs.iter().map(String::as_str).collect();let p=assemble(&refs).unwrap();
    let mut names=Vec::new();let mut bound=Vec::new();
    for n in 0..16{for i in 0..32{let name=format!("p{n:02}:i{i:02}");bound.push(p.item_by_name(&name).unwrap());names.push(name);}}
    for name in ["item_lookup","exact_recipe_match"]{
        for r in 0..18{
            let(mut digest,t,wall)=(0u64,cpu(),Instant::now());let ops=65536;
            for i in 0..ops{
                let at=(i*73)%names.len();
                if name=="item_lookup"{digest=digest.wrapping_add(p.item_by_name(black_box(&names[at])).unwrap().id().raw()as u64);}
                else{digest=digest.wrapping_add(p.match_shapeless(black_box(&[(bound[at],2)])).unwrap().unwrap().output.0.raw()as u64);}
            }
            println!("{name},{r},{ops},{},{},16,{},{},{},{}",cpu()-t,wall.elapsed().as_nanos(),p.registry().len(),p.items().len(),p.recipes().len(),digest);
        }
    }
}
