// SPDX-License-Identifier: Apache-2.0
fn main(){
    let p=std::env::args().nth(1).unwrap_or_default().parse::<i32>().unwrap_or(-1);
    match phonebench::run(p){
        Ok(s)=>println!("{s}"),
        Err(e)=>{println!("{}",phonebench::error_json(e));std::process::exit(1)}
    }
}
