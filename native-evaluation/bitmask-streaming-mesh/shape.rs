fn shape(case:&str,seed:u32,x:i32,y:i32,z:i32)->usize{
    let r=(x as u32).wrapping_mul(0x9e37_79b1)^(z as u32).wrapping_mul(0x85eb_ca77)^(y as u32).wrapping_mul(0xc2b2_ae3d)^seed;
    let q=r^(r>>15);
    match case{
        "terrain"=>if y==0 {1+(q%6)as usize} else if y==1&&q%127==0{7}else{0},
        "empty"=>0,
        "solid"=>1+(q%7)as usize,
        "unsupported"=>8,
        "checker"=>if (x+y+z)&1==0{1+(q%7)as usize}else{0},
        "sparse"=>if q%37==0{1+(q%7)as usize}else if q%79==0{8}else{0},
        "dense"=>if q%9==0{0}else if q%13==0{8}else{1+(q%7)as usize},
        // Synthetic aggregate-inspired classes: air-dominant, mixed,
        // other-only; not actual Minecraft coordinates or state distribution.
        "adversarial"=>{let i=x.rem_euclid(16)as usize+16*z.rem_euclid(16)as usize+256*y.rem_euclid(16)as usize;if (0..64).any(|j|(17+j*67)%4096==i)||(x+y+z)&1==0{3}else{0}},
        "clustered"=>if x.rem_euclid(16)<12{3}else{0},
        "aggregate"=>{
            let sx=x.div_euclid(16)as u32;let sz=z.div_euclid(16)as u32;
            let class=(sx.wrapping_mul(131)^sz.wrapping_mul(17)^seed)%216;
            if class<135{0}else if class<153{3}else if q%5==0{0}else{1+(q%7)as usize}
        }
        _=>unreachable!()
    }
}
