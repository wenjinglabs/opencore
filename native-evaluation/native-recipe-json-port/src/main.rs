//! Original native data-only recipe port validator, does not run the source game.
#![forbid(unsafe_code)]
use native_mod_recipes::{assemble,register,fingerprint_hex,IndexPolicy,Input,Inventory,Pack,RecipeRegistry,Stack,Error};
use std::{env,fs,io::Read,path::Path};
use std::os::unix::fs::{OpenOptionsExt,MetadataExt};
// Linux x86_64 and Android aarch64 differ in O_NOFOLLOW. Use the
// actual target fcntl headers' values, not the desktop value on Android.
#[cfg(all(target_os="android",target_arch="aarch64"))]
const NOFOLLOW:i32=0o100000;
#[cfg(all(target_os="linux",target_arch="x86_64"))]
const NOFOLLOW:i32=0o400000;
const NONBLOCK:i32=0o4000;
const CLOEXEC:i32=0o2000000;
fn stamp(m:&fs::Metadata)->(u64,u64,u64,i64,i64,i64,i64){
    (m.dev(),m.ino(),m.len(),m.mtime(),m.mtime_nsec(),m.ctime(),m.ctime_nsec())
}
fn read(path:&str)->String{
    let f=fs::OpenOptions::new().read(true).custom_flags(NOFOLLOW|NONBLOCK|CLOEXEC)
        .open(Path::new(path)).expect("explicit local regular fixture");
    let before=f.metadata().expect("input stat");
    assert!(before.is_file()&&before.len()>0&&before.len()<=65536,"bounded regular input");
    let mut data=Vec::new();(&f).take(65537).read_to_end(&mut data).expect("read bounded file");
    let after=f.metadata().expect("input stat after read");
    assert!(data.len()as u64==before.len()&&stamp(&before)==stamp(&after),"input held identity/size changed");
    String::from_utf8(data).expect("UTF8 only")
}
fn item(p:&Pack,name:&str,count:u8)->Stack{
    Stack{item:p.item_by_name(&format!("bridge_demo:{name}")).expect("declared item"),count}
}
fn count(p:&Pack,i:&Inventory,s:Stack)->u16{
    (0..i.len()).filter_map(|k|i.get_slot(p,k).unwrap()).filter(|x|x.item==s.item).map(|x|u16::from(x.count)).sum()
}
fn oracle(p:&Pack,r:&RecipeRegistry<'_>){
    assert_eq!(r.len(),11);
    let a=item(p,"paper",1);let b=item(p,"stick",1);let result=item(p,"flint",2);
    let mut grids=0usize;let mut hits=0usize;
    for width in [2usize,3] {
        let n=width*width;
        let limit=3usize.pow(n as u32);
        for mut code in 0..limit {
            let mut cells=vec![None;n];let mut vals=vec![0u8;n];
            for k in 0..n {vals[k]=(code%3)as u8;code/=3;cells[k]=match vals[k]{1=>Some(a),2=>Some(b),_=>None};}
            let expected=(0..=(width-2)).any(|y|(0..=(width-2)).any(|x|[false,true].into_iter().any(|mirror|{
                let mut reference=vec![0u8;n];
                let pattern=if mirror{[2,1,1,0]}else{[1,2,0,1]};
                for dy in 0..2{for dx in 0..2{reference[(y+dy)*width+x+dx]=pattern[dy*2+dx];}}
                reference==vals
            })));
            let actual=r.match_preferred(Input::Grid{width:width as u8,cells:&cells});grids+=1;
            if vals.iter().all(|&v|v==0){assert!(!expected&&matches!(actual,Err(Error::Count)));continue}
            let actual=actual.unwrap();
            assert_eq!(actual.is_some(),expected);
            if let Some(m)=actual {hits+=1;assert_eq!((m.output,m.output_count,m.consumed),(result.item,2,3));}
        }
    }
    assert_eq!(hits,10);
    let q=[item(p,"string",2),item(p,"copper",1)];
    let r2=item(p,"redstone",1);
    let m=r.match_preferred(Input::Shapeless(&q)).unwrap().unwrap();
    assert_eq!((m.output,m.output_count,m.consumed),(r2.item,1,3));
    assert!(r.match_preferred(Input::Shapeless(&[item(p,"string",3),q[1]])).unwrap().is_none());
    let mut slots=Inventory::new(p,4).unwrap();
    slots.insert(p,a.item,2).unwrap();slots.insert(p,b.item,1).unwrap();
    let before=slots.clone();
    let crafted=r.craft_preferred(&mut slots,Input::Grid{width:2,cells:&[Some(a),Some(b),None,Some(a)]}).unwrap();
    assert_eq!((crafted.output,crafted.count,crafted.consumed),(result.item,2,3));
    assert_eq!(count(p,&slots,a),0);assert_eq!(count(p,&slots,b),0);assert_eq!(count(p,&slots,result),2);
    assert_ne!(slots,before);let snapshot=slots.clone();
    assert!(r.craft_preferred(&mut slots,Input::Grid{width:2,cells:&[Some(a),Some(b),None,Some(a)]}).is_err());assert_eq!(slots,snapshot);
    let mut i=Inventory::new(p,2).unwrap();i.insert(p,q[0].item,2).unwrap();i.insert(p,q[1].item,1).unwrap();
    let crafted=r.craft_preferred(&mut i,Input::Shapeless(&[q[1],q[0]])).unwrap();
    assert_eq!((crafted.output,crafted.count,crafted.consumed),(r2.item,1,3));
    assert_eq!(count(p,&i,r2),1);assert_eq!(count(p,&i,q[0]),0);assert_eq!(count(p,&i,q[1]),0);
    println!("PASS exact {grids} independent grid queries, {hits} translated/mirrored hits; actual shaped/shapeless atomic craft, insufficient-input unchanged, no gameplay claim");
}
fn main(){
    let a:Vec<_>=env::args().collect();assert!(a.len()==3||a.len()==4);
    let doc=read(&a[2]);let p=assemble(&[&doc]).expect("actual native pack authority");
    if a[1]=="fingerprint" {assert_eq!(a.len(),3);println!("{}",fingerprint_hex(p.fingerprint()));return}
    assert!(a[1]=="verify"||a[1]=="fixture");assert_eq!(a.len(),4);
    let recipe=read(&a[3]);
    let reg=register(&p,&[&recipe],IndexPolicy::Indexed).expect("actual native registry authority");
    println!("validated {} native recipe rows; registry {}",reg.len(),fingerprint_hex(reg.fingerprint()));
    if a[1]=="fixture"{oracle(&p,&reg)}
}
