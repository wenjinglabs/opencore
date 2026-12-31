// SPDX-License-Identifier: Apache-2.0
//! Entirely original synthetic section bytes; no game world data.
use crate::{owner::{Registry,Key,Format,Section,codec::{ColdSection,CELLS}},section_play::{Frame,ORIGINAL,UNSUPPORTED}};
pub fn registry()->Registry{
    let mut lines=ORIGINAL.to_vec();lines.push(UNSUPPORTED);Registry::new(&lines).unwrap()
}
pub const fn shape_flat(_x:i32,y:i32,_z:i32)->usize{if y==0{3}else{0}}
pub fn incoming_keys(old:Option<Frame>,target:Frame,radius:u8)->Vec<Key>{
    let c=target.center();let r=i32::from(radius);let mut keys=Vec::new();
    for x in c.x-r..=c.x+r{for z in c.z-r..=c.z+r{
        let k=Key{x,z};if !old.is_some_and(|f|f.contains(k)){keys.push(k);}
    }}keys
}
pub fn bytes(reg:&Registry,key:Key,layer:i32,format:Format,shape:impl Fn(i32,i32,i32)->usize)->Vec<u8>{
    let origin=[key.x*16,layer*16,key.z*16];
    let mut names=ORIGINAL.to_vec();names.push(UNSUPPORTED);
    let ids:Vec<_>=names.iter().map(|line|reg.parse_line(line).unwrap().raw()).collect();
    let indexes:[usize;CELLS]=std::array::from_fn(|i|shape(origin[0]+(i%16)as i32,(i/256)as i32,origin[2]+((i/16)%16)as i32));
    match format{
        Format::Mcs2=>{
            let lines:Vec<&str>=indexes.iter().map(|&i|names[i]).collect();
            Section::from_lines(origin,reg,&lines).unwrap().save(reg).unwrap()
        }
        Format::Mcc1=>{
            let raw=std::array::from_fn(|i|ids[indexes[i]]);
            ColdSection::encode(reg,reg.fingerprint(),origin,&raw).unwrap().bytes().to_vec()
        }
    }
}
pub fn inputs(reg:&Registry,old:Option<Frame>,target:Frame,radius:u8,format:Format,shape:impl Fn(i32,i32,i32)->usize)->Vec<(Key,Vec<u8>)>{
    incoming_keys(old,target,radius).into_iter().map(|k|(k,bytes(reg,k,target.layer(),format,&shape))).collect()
}
pub fn refs(v:&[(Key,Vec<u8>)])->Vec<(Key,&[u8])>{v.iter().map(|(k,b)|(*k,b.as_slice())).collect()}
