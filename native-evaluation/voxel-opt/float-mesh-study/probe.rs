// SPDX-License-Identifier: Apache-2.0
//! Exact float mesh, direct dense-neighbor scan experiment (not runtime default).
mod world {
    include!(env!("FLOAT_MESH_WORLD_SOURCE"));
    const W:usize=WIDTH as usize;
    const H:usize=HEIGHT as usize;
    const D:usize=DEPTH as usize;
    const PLANE:usize=W*D;
    const fn colors()->[[[f32;3];6];7] {
        let mut result=[[[0.;3];6];7];let mut b=0;
        while b<7 {let mut f=0;while f<6{let mut c=0;while c<3{
            result[b][f][c]=PALETTE[b][c]*FACES[f].brightness;c+=1
        }f+=1}b+=1}result
    }
    const COLORS:[[[f32;3];6];7]=colors();
    impl World {
        #[inline(never)]
        pub fn mesh_scan(&self,out:&mut Vec<Vertex>,cached_colors:bool,bulk:bool){
            // The original renderer starts empty and grows by pushes. Preserve
            // arbitrary externally supplied capacity behavior with the original path.
            if bulk && out.capacity()!=0 && (out.capacity()<4 || !out.capacity().is_power_of_two()){self.mesh(out);return;}
            out.clear();
            let blocks=self.mesh_blocks();
            if bulk && blocks.iter().all(|&b|b==0){return;}
            for y in 0..H{for z in 0..D{
                let base=(y*D+z)*W;
                for x in 0..W{
                    let i=base+x;
                    let b=blocks[i] as usize;
                    if b==0 {continue}
                    let mut faces=0u8;
                    if x==W-1 || blocks[i+1]==0 {faces|=1;}
                    if x==0 || blocks[i-1]==0 {faces|=2;}
                    if y==H-1 || blocks[i+PLANE]==0 {faces|=4;}
                    if y==0 || blocks[i-PLANE]==0 {faces|=8;}
                    if z==D-1 || blocks[i+W]==0 {faces|=16;}
                    if z==0 || blocks[i-W]==0 {faces|=32;}
                    // Stable low-bit traversal: exactly original face/triangle order.
                    while faces!=0 {
                        let f=faces.trailing_zeros() as usize;faces&=faces-1;
                        let face=&FACES[f];
                        let color=if cached_colors{COLORS[b][f]}else{
                            let base=PALETTE[b];let shade=face.brightness;
                            [base[0]*shade,base[1]*shade,base[2]*shade]
                        };
                        if bulk{
                            // Match the original first push's four-slot growth seed.
                            // Subsequent bulk extensions then preserve power-of-two capacity.
                            if out.capacity()==0{out.reserve(4);}
                            let quad=[0,1,2,0,2,3].map(|c|{
                                let [u,v,w]=face.corners[c];
                                Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color}
                            });
                            out.extend_from_slice(&quad);
                        }else{
                            for c in [0,1,2,0,2,3]{
                                let [u,v,w]=face.corners[c];
                                out.push(Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color});
                            }
                        }
                    }
                }
            }}
        }
    }
}
use world::{World,Vertex,WIDTH,HEIGHT,DEPTH};
use std::{hint::black_box,time::Instant};
fn equivalent(a:&[Vertex],b:&[Vertex])->bool{
    a.len()==b.len()&&a.iter().zip(b).all(|(a,b)|a.position.iter().chain(&a.color).zip(b.position.iter().chain(&b.color)).all(|(a,b)|a.to_bits()==b.to_bits()))
}
fn random(s:&mut u32)->u32{*s^=*s<<13;*s^=*s>>17;*s^=*s<<5;*s}
fn scene(kind:usize,seed:u32)->World{
    let mut w=World::new(seed);let mut state=seed|1;
    if kind!=0{for y in 0..HEIGHT{for z in 0..DEPTH{for x in 0..WIDTH{
        let r=random(&mut state);let b=match kind{
            1=>0,2=>1+((x+y+z)%6)as u8,3=>if (x+y+z)%2==0{1+(r%6)as u8}else{0},
            4=>if r%16==0{1+((r>>8)%6)as u8}else{0},
            5=>if r%8!=0{1+((r>>8)%6)as u8}else{0},
            _=>unreachable!()
        };w.set(x,y,z,b);
    }}}}
    w
}
fn verify(){
    let mut a=Vec::new();let mut b=Vec::new();let mut c=Vec::new();let mut vertices=0u64;
    for kind in 0..6{for seed in [0,1,91,0x45a9_77c1,u32::MAX]{
        let mut w=scene(kind,seed);let mut s=seed|1;
        for step in 0..30{
            if step!=0 {let n=random(&mut s);w.set((n%WIDTH as u32)as i32,((n>>8)%HEIGHT as u32)as i32,((n>>16)%DEPTH as u32)as i32,((n>>24)%7)as u8);}
            w.mesh(&mut a);w.mesh_scan(&mut b,false,false);w.mesh_scan(&mut c,true,true);
            assert!(equivalent(&a,&b)&&equivalent(&a,&c),"scene {kind} seed {seed} step {step}");
            assert_eq!(a.capacity(),b.capacity());assert_eq!(a.capacity(),c.capacity());
            vertices+=a.len()as u64;
        }
    }}
    for cap in [1,2,3,4,5,6,7,8,9,11,13,31,63,127,255]{
        let mut a=Vec::with_capacity(cap);let mut c=Vec::with_capacity(cap);
        for kind in [1,0,3,1,5,4,2]{
            let w=scene(kind,63);w.mesh(&mut a);w.mesh_scan(&mut c,true,true);
            assert!(equivalent(&a,&c));assert_eq!(a.capacity(),c.capacity());
        }
    }
    eprintln!("PASS 900 exact ordered meshes, {vertices} vertices, all f32 bit patterns, capacity parity and 105 nonstandard-capacity/fallback transitions");
}
#[repr(C)]struct Timespec{sec:i64,nsec:i64}
unsafe extern "C"{fn clock_gettime(clock:i32,ts:*mut Timespec)->i32;}
fn thread_ns()->u128{let mut t=Timespec{sec:0,nsec:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);t.sec as u128*1_000_000_000+t.nsec as u128}
fn time(w:&World,mode:usize,reps:usize,out:&mut Vec<Vertex>)->(u128,u128){
    let cpu=thread_ns();let start=Instant::now();for _ in 0..reps{
        match mode{0=>w.mesh(out),1=>w.mesh_scan(out,false,false),_=>w.mesh_scan(out,true,true)}
        black_box(out.as_slice());
    }(start.elapsed().as_nanos(),thread_ns()-cpu)
}
fn main(){
    verify();
    println!("scene,pair,order,a_ns,b_ns,c_ns,a_cpu_ns,b_cpu_ns,c_cpu_ns,reps,vertices,a_capacity,b_capacity,c_capacity");
    for kind in 0..6{
        let w=scene(kind,0x45a9_77c1);let mut a=Vec::new();let mut b=Vec::new();let mut c=Vec::new();
        w.mesh(&mut a);w.mesh_scan(&mut b,false,false);w.mesh_scan(&mut c,true,true);
        let reps=if kind==3||kind==5{30}else{180};
        for pair in 0..12{
            let order=match pair%6{0=>[0,1,2],1=>[2,1,0],2=>[1,0,2],3=>[2,0,1],4=>[0,2,1],_=>[1,2,0]};
            let mut elapsed=[(0,0);3];for mode in order{
                elapsed[mode]=match mode{0=>time(&w,mode,reps,&mut a),1=>time(&w,mode,reps,&mut b),_=>time(&w,mode,reps,&mut c)};
            }
            assert!(equivalent(&a,&b)&&equivalent(&a,&c));assert_eq!(a.capacity(),b.capacity());assert_eq!(a.capacity(),c.capacity());
            println!("{kind},{pair},{}{}{},{},{},{},{},{},{},{reps},{},{},{},{}",order[0],order[1],order[2],elapsed[0].0,elapsed[1].0,elapsed[2].0,elapsed[0].1,elapsed[1].1,elapsed[2].1,a.len(),a.capacity(),b.capacity(),c.capacity());
        }
    }
}
