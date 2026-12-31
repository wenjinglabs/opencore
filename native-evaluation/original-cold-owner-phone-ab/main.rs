include!("bench_core.rs");
fn main(){
 let args:Vec<_>=std::env::args().collect();
 let code=match args.as_slice(){[_,p] if p=="quick"=>1,[_,p] if p=="full"=>2,_=>{eprintln!("usage: cold-owner-ab quick|full");std::process::exit(2)}};
 match run_report(code){Ok(s)=>println!("{s}"),Err(e)=>{eprintln!("benchmark refused: {e:?}");std::process::exit(1)}}
}
