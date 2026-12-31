//! Synthetic exact matching benchmark; host thread CPU + monotonic wall.
//! Setup/pack parse/recipe index assembly outside timed loops.
use native_mod_recipes::{Pack,RecipeRegistry,IndexPolicy,MatchPath,Inventory,assemble,register,fingerprint_hex,fixtures::{self,Request,bag,grid,stack,doc}};
use std::{hint::black_box,time::Instant};
#[cfg(all(target_os="linux",target_arch="x86_64"))]
#[repr(C)]struct Timespec{sec:i64,ns:i64}
#[cfg(all(target_os="linux",target_arch="x86_64"))]
unsafe extern "C"{fn clock_gettime(id:i32,out:*mut Timespec)->i32;}
#[cfg(all(target_os="linux",target_arch="x86_64"))]
fn cpu()->u64{
    let mut t=Timespec{sec:0,ns:0};
    // Linux x86-64 ABI, CLOCK_THREAD_CPUTIME_ID=3, writable exact timespec.
    // No foreign untrusted recipe or unsafe in the library.
    assert_eq!(unsafe{clock_gettime(3,&mut t)},0);
    assert!(t.sec>=0&&(0..1_000_000_000).contains(&t.ns));
    t.sec as u64*1_000_000_000+t.ns as u64
}
#[cfg(not(all(target_os="linux",target_arch="x86_64")))]
fn cpu()->u64{panic!("host benchmark only Linux x86-64")}
fn pack()->Pack{
    fn text(owner:&str)->String{
        let mut s=format!("NMOD1\t{owner}\t1.0.0\nitem\t{owner}:product\t64\tplain\nitem\t{owner}:join\t64\tplain\n");
        for i in 0..64{s.push_str(&format!("item\t{owner}:in{i:02}\t64\tplain\n"));}s
    }
    let a=text("bench_a");let b=text("bench_b");assemble(&[&b,&a]).unwrap()
}
struct Case{request:Request,expected:Option<String>}
fn overlays(pack:&Pack,count:usize)->(Vec<String>,Vec<Case>){
    let mut docs=Vec::new();let mut cases=Vec::new();
    for (owner,n)in [("bench_a",count.min(512)),("bench_b",count.saturating_sub(512))]{
        if n==0{continue}
        let mut rows=Vec::new();
        for i in 0..n{
            let name=format!("{owner}:r{i:04}");
            let a=format!("{owner}:in{:02}",(i/3)%64);let b=format!("{owner}:join");
            let count=(i/3/64+1)as u8;let out=1+(i%3)as u8;
            let at=stack(pack,&a,if i%3==0{count}else{1});let bt=stack(pack,&b,count);
            let miss_a=stack(pack,&a,64);
            let (row,hit,miss)=match i%3{
                0=>(
                    format!("recipe\t{name}\tshapeless\t{owner}:product\t{out}\t{a}={count}"),
                    if i%2==0{bag(&[at])}else{grid(2,&[None,Some(at),None,None])},
                    bag(&[miss_a])),
                1=>(
                    format!("recipe\t{name}\tshaped2\t{owner}:product\t{out}\t{a}=1\t-\t{b}={count}\t-"),
                    grid(2,&[Some(at),None,Some(bt),None]),grid(2,&[None,Some(at),None,Some(bt)])),
                _=>(
                    format!("recipe\t{name}\tshaped3\t{owner}:product\t{out}\t-\t{a}=1\t-\t-\t{b}={count}\t-\t-\t-\t-"),
                    grid(3,&[None,Some(at),None,None,Some(bt),None,None,None,None]),
                    grid(3,&[Some(at),None,None,None,Some(bt),None,None,None,None])),
            };
            rows.push(row);cases.push(Case{request:hit,expected:Some(name)});cases.push(Case{request:miss,expected:None});
        }
        docs.push(doc(pack,owner,&rows.join("\n")));
    }
    (docs,cases)
}
struct Timing{cpu:u64,wall:u128,digest:u64}
#[inline(never)]fn run(reg:&RecipeRegistry<'_>,path:MatchPath,cases:&[Case],order:&[usize])->u64{
    let mut h=0x145fe2c16ba2c1a9u64;
    for &i in order{
        let r=reg.match_input(black_box(cases[i].request.input()),path).expect("prevalidated query");
        let q=if let Some(m)=r{
            (m.name.len()as u64)<<48|u64::from(*m.name.as_bytes().last().unwrap())<<40|u64::from(m.output.id().raw())<<24|u64::from(m.consumed)<<8|u64::from(m.output_count)
        }else{0};
        h=h.rotate_left(5)^q.wrapping_mul(0x9e3779b97f4a7c15);
    }black_box(h)
}
fn timed(reg:&RecipeRegistry<'_>,path:MatchPath,cases:&[Case],order:&[usize])->Timing{
    let start=cpu();let wall=Instant::now();
    let digest=run(black_box(reg),path,black_box(cases),black_box(order));
    Timing{cpu:cpu()-start,wall:wall.elapsed().as_nanos(),digest}
}
fn median(mut v:Vec<f64>)->f64{v.sort_by(|a,b|a.total_cmp(b));(v[v.len()/2]+v[(v.len()-1)/2])*0.5}
fn bench(raw_pairs:bool)->Result<(),String>{
    let p=pack();
    for n in [1,8,32,128,512,1024]{
        let(docs,cases)=overlays(&p,n);let text=docs.iter().map(String::as_str).collect::<Vec<_>>();
        let a=register(&p,&text,IndexPolicy::ScanOnly).map_err(|e|e.to_string())?;
        let b=register(&p,&text,IndexPolicy::Indexed).map_err(|e|e.to_string())?;
        if a.fingerprint()!=b.fingerprint()||a.len()!=n||b.len()!=n{return Err("registry mismatch".into())}
        // Independent authored expected names, exact hit and miss; compare
        // every full result before benchmark, not just paired digests.
        for c in &cases{
            let x=a.match_input(c.request.input(),MatchPath::Scan).map_err(|e|e.to_string())?;
            let y=b.match_input(c.request.input(),MatchPath::Indexed).map_err(|e|e.to_string())?;
            if x!=y||x.map(|m|m.name)!=c.expected.as_deref(){return Err("exact match oracle mismatch".into())}
        }
        let mut rng=0x8177d983af32017u64;let mut order=Vec::with_capacity(32768);
        for _ in 0..32768{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;order.push((rng as usize)%cases.len());}
        let expected=run(&a,MatchPath::Scan,&cases,&order);
        for _ in 0..2{if run(&a,MatchPath::Scan,&cases,&order)!=expected||run(&b,MatchPath::Indexed,&cases,&order)!=expected{return Err("warmup parity".into())}}
        let mut pairs=Vec::new();
        for i in 0..16{
            let(x,y)=if i%2==0{let x=timed(&a,MatchPath::Scan,&cases,&order);let y=timed(&b,MatchPath::Indexed,&cases,&order);(x,y)}
            else{let y=timed(&b,MatchPath::Indexed,&cases,&order);let x=timed(&a,MatchPath::Scan,&cases,&order);(x,y)};
            if x.digest!=expected||y.digest!=expected||x.cpu==0||y.cpu==0{return Err("timed parity".into())}
            pairs.push((x,y));
        }
        let ops=order.len()as f64;
        let acpu=median(pairs.iter().map(|(x,_)|x.cpu as f64/ops).collect());
        let bcpu=median(pairs.iter().map(|(_,y)|y.cpu as f64/ops).collect());
        let awall=median(pairs.iter().map(|(x,_)|x.wall as f64/ops).collect());
        let bwall=median(pairs.iter().map(|(_,y)|y.wall as f64/ops).collect());
        let delta=median(pairs.iter().map(|(x,y)|100.*(y.cpu as f64/x.cpu as f64-1.)).collect());
        let wins=pairs.iter().filter(|(x,y)|y.cpu<x.cpu).count();
        let hits=order.iter().filter(|&&i|cases[i].expected.is_some()).count();
        let mut raw=String::new();
        if raw_pairs{
            use std::fmt::Write;
            raw.push_str(",\"samples\":[");
            for(i,(x,y))in pairs.iter().enumerate(){
                if i!=0{raw.push(',');}
                let _=write!(&mut raw,"{{\"order\":\"{}\",\"scan_cpu_ns\":{},\"indexed_cpu_ns\":{},\"scan_wall_ns\":{},\"indexed_wall_ns\":{},\"scan_digest\":\"{:016x}\",\"indexed_digest\":\"{:016x}\"}}",
                    if i%2==0{"AB"}else{"BA"},x.cpu,y.cpu,x.wall,y.wall,x.digest,y.digest);
            }
            raw.push(']');
        }
        println!("{{\"recipes\":{n},\"operations\":{},\"pairs\":16,\"authored_cases\":{},\"hit_queries\":{hits},\"miss_queries\":{},\"scan_cpu_ns_per_op\":{acpu:.3},\"indexed_cpu_ns_per_op\":{bcpu:.3},\"scan_wall_ns_per_op\":{awall:.3},\"indexed_wall_ns_per_op\":{bwall:.3},\"median_paired_cpu_delta_percent\":{delta:.3},\"indexed_wins\":{wins},\"scan_registry_backing\":{},\"indexed_registry_backing\":{},\"index_bytes\":{},\"exact_oracle\":true{raw}}}",order.len(),cases.len(),order.len()-hits,a.memory().retained_backing(),b.memory().retained_backing(),b.memory().index_capacity_bytes);
    }
    Ok(())
}
fn synthetic()->Result<(),String>{
    let p=fixtures::representative_pack();let d=fixtures::overlay(&p);let(a,b)=fixtures::pair_registry(&p,&d);
    let q=grid(3,&[Some(stack(&p,"native_demo:slate_chunk",64));9]);
    let base=Inventory::from_slots(&p,&[Some(stack(&p,"native_demo:slate_chunk",64));9]).map_err(|e|format!("{e:?}"))?;
    let mut x=base.clone();let mut y=base.clone();let expected=a.craft(&mut x,q.input(),MatchPath::Scan).map_err(|e|e.to_string())?;
    let actual=b.craft(&mut y,q.input(),MatchPath::Indexed).map_err(|e|e.to_string())?;
    if x!=y||expected!=actual||actual.consumed!=576||actual.count!=2||x.revision()!=base.revision()+1{return Err("synthetic atomic parity".into())}
    println!("{{\"status\":\"synthetic_recipe_registry_exact\",\"pack_fingerprint\":\"{}\",\"recipe_fingerprint\":\"{}\",\"recipes\":{},\"scan_registry_backing\":{},\"indexed_registry_backing\":{},\"index_bytes\":{},\"key_inline_bytes\":{},\"query_inline_bytes\":{},\"inventory_object_bytes\":{},\"transaction_plan_bytes\":{},\"max_shaped_consumed\":{},\"output_count\":{},\"revision_delta\":1,\"world_written\":false}}",fingerprint_hex(p.fingerprint()),fingerprint_hex(b.fingerprint()),a.len(),a.memory().retained_backing(),b.memory().retained_backing(),b.memory().index_capacity_bytes,b.memory().fixed_key_bytes,b.memory().fixed_query_bytes,Inventory::object_bytes(),Inventory::slot_array_bytes(),actual.consumed,actual.count);
    Ok(())
}
fn main(){
    let arg=std::env::args().nth(1);let r=match arg.as_deref(){Some("bench")=>bench(false),Some("bench-raw")=>bench(true),Some("synthetic")=>synthetic(),_=>Err("usage: native-recipes-probe synthetic|bench|bench-raw".into())};if let Err(e)=r{eprintln!("recipe probe failed: {e}");std::process::exit(1)}
}
