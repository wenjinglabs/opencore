// SPDX-License-Identifier: Apache-2.0
fn main(){
 let args:Vec<_>=std::env::args().skip(1).collect();
 let result=match args.as_slice(){
  [p]=>phonebench::run(p.parse::<i32>().unwrap_or(-1)),
  [p,m,w]=>phonebench::run_configured(p.parse::<i32>().unwrap_or(-1),m.parse::<i32>().unwrap_or(-1),w.parse::<i32>().unwrap_or(-1)),
  _=>Err("invalid_profile")
 };
 match result{Ok(s)=>println!("{s}"),Err(e)=>{println!("{}",phonebench::error_json(e));std::process::exit(1)}}
}
