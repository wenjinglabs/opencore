// SPDX-License-Identifier: Apache-2.0
fn main(){
    let mut args=std::env::args().skip(1);
    let mut number=||args.next().and_then(|v|v.parse::<i32>().ok()).unwrap_or(-1);
    let (suite,profile)=(number(),number());
    let r=if args.next().is_some(){Err("invalid_arguments")}else{rendererbench::run(suite,profile)};
    match r{Ok(s)=>println!("{s}"),Err(e)=>{println!("{}",rendererbench::error_json(e));std::process::exit(1)}}
}
