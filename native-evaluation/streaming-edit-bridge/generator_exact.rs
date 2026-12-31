// SPDX-License-Identifier: Apache-2.0
// Exact original 0.17 generator functions, extracted by generate.py.
fn mix(seed:i32,x:i32,z:i32)->u32{
    let mut v=(seed as u32)^(x as u32).wrapping_mul(0x9e3779b1)^(z as u32).wrapping_mul(0x85ebca77);
    v^=v>>16;v=v.wrapping_mul(0x7feb352d);v^=v>>15;v=v.wrapping_mul(0x846ca68b);v^(v>>16)
}
pub fn generated_id(seed:i32,x:i32,y:i32,z:i32)->usize{
    if y==0{return 1+(mix(seed,x.div_euclid(4),z.div_euclid(4))%6)as usize}
    let(lx,lz)=(x.rem_euclid(16),z.rem_euclid(16));
    let pillar=matches!((lx,lz),(2,2)|(2,7)|(2,13)|(7,2)|(7,13)|(13,2)|(13,7)|(13,13));
    if pillar&&y>0{
        let h=1+(mix(seed,x,z)%4)as i32;
        if y<h{return 5}if y==h{return if mix(seed^0x1753,x,z)&1==0{6}else{7}}
    }
    0
}
pub const GENERATOR_FINGERPRINT:[u8;32]=[96,40,207,13,172,120,245,36,230,92,0,81,81,140,173,239,147,25,162,71,199,60,87,67,142,254,111,186,116,142,86,106];
