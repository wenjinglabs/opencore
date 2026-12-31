//! Small original, finite voxel world for the experimental Rust vertical slice.
//! All coordinates are blocks, all nonzero IDs are solid/opaque, Y points up.
//! No imported art, gameplay, assets, textures or external dependencies.
pub const WIDTH:i32=32;
pub const HEIGHT:i32=24;
pub const DEPTH:i32=32;
/// Horizontal columns of 16 by 16 blocks, including every vertical layer.
pub const CHUNK_SIZE:i32=16;
pub const CHUNK_COUNT:usize=4;
const VOLUME:usize=(WIDTH*HEIGHT*DEPTH)as usize;
pub(crate) const MAX_BLOCK:u8=6;
const HEADER:usize=12;
const PACKED:usize=VOLUME/2;
const SAVE_BYTES:usize=HEADER+PACKED+4;

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Vertex{pub position:[f32;3],pub color:[f32;3]}

pub struct World {
    blocks:Vec<u8>,
    seed:u32,
    revision:u64,
    chunk_revisions:[u64;CHUNK_COUNT],
}

impl World {
    /// Seeded integer-only terrain. The center is a flat 7×7 spawn clearing:
    /// surface blocks occupy y=6; the first empty layer is y=7.
    pub fn new(seed:u32)->Self {
        let mut out=Self{blocks:vec![0;VOLUME],seed,revision:1,chunk_revisions:[1;CHUNK_COUNT]};
        for z in 0..DEPTH {
            for x in 0..WIDTH {
                let center=(x-WIDTH/2).abs()<=3&&(z-DEPTH/2).abs()<=3;
                let h=if center{6}else{terrain_height(seed,x,z)};
                for y in 0..=h {
                    let b=if y==h {if h<=4{4}else{1}}
                        else if y>=h-2 {2}else{3};
                    out.blocks[index(x,y,z)]=b;
                }
            }
        }
        // A few stylized original trees, avoiding world boundaries and the
        // spawn clearing (including every leaf). The fixed grid bounds density.
        for gz in 0..4 {
            for gx in 0..4 {
                let r=hash(seed^0x6ef5_ac03,gx,gz);
                let x=3+gx*8+(r%3)as i32-1;
                let z=3+gz*8+((r>>5)%3)as i32-1;
                if x<2||z<2||x>=WIDTH-2||z>=DEPTH-2||
                    ((x-WIDTH/2).abs()<=6&&(z-DEPTH/2).abs()<=6)||r%3==0{continue;}
                let h=terrain_height(seed,x,z);
                if out.get(x,h,z)!=1{continue;}
                let trunk=3+((r>>10)&1)as i32;
                for y in h+1..=h+trunk{out.blocks[index(x,y,z)]=5;}
                for dy in -1i32..=1{
                    let y=h+trunk+dy;
                    for dz in -1i32..=1{
                        for dx in -1i32..=1{
                            if dx.abs()+dz.abs()+dy.abs()>2{continue;}
                            let i=index(x+dx,y,z+dz);
                            if out.blocks[i]==0{out.blocks[i]=6;}
                        }
                    }
                }
            }
        }
        out
    }
    /// Out-of-bounds cells are air, independent of any collision boundary policy.
    #[inline]
    pub fn get(&self,x:i32,y:i32,z:i32)->u8{
        if in_bounds(x,y,z){self.blocks[index(x,y,z)]}else{0}
    }
    /// Immutable, dense storage for chunk-mask construction only. Constructors
    /// and checked load always establish the exact finite-world length.
    #[inline]
    pub(crate) fn mesh_blocks(&self)->&[u8;VOLUME]{
        self.blocks.as_slice().try_into().expect("finite-world storage invariant")
    }
    /// True only if a valid in-world block was changed. A failed/no-op change
    /// never increments revision. Unknown IDs are rejected, not clamped.
    #[inline]
    pub fn set(&mut self,x:i32,y:i32,z:i32,block:u8)->bool{
        if block>MAX_BLOCK||!in_bounds(x,y,z){return false;}
        let b=&mut self.blocks[index(x,y,z)];
        if *b==block{return false;}
        *b=block;
        self.revision=self.revision.wrapping_add(1);
        // Exactly the chunks whose own voxels or face-neighbor visibility might
        // have changed. Y is unsplit; diagonal neighbors share no face.
        let chunk=(x/CHUNK_SIZE+2*(z/CHUNK_SIZE))as usize;
        self.bump_chunk(chunk);
        if x==CHUNK_SIZE-1 {self.bump_chunk(chunk+1);}
        if x==CHUNK_SIZE {self.bump_chunk(chunk-1);}
        if z==CHUNK_SIZE-1 {self.bump_chunk(chunk+2);}
        if z==CHUNK_SIZE {self.bump_chunk(chunk-2);}
        true
    }
    #[inline]
    fn bump_chunk(&mut self,chunk:usize){
        self.chunk_revisions[chunk]=self.chunk_revisions[chunk].wrapping_add(1);
    }
    /// Process-local mesh generation per 16×24×16 column. Index:
    /// x/16 + 2*(z/16) for valid block coordinates. Invalid index => None.
    /// On loading/replacing a world, callers must invalidate all mesh caches;
    /// these generations (like revision()) are never part of the save format.
    #[inline]
    pub fn chunk_revision(&self,chunk:usize)->Option<u64>{self.chunk_revisions.get(chunk).copied()}
    #[inline]
    pub fn revision(&self)->u64{self.revision}
    /// Rebuild exposed faces only (no interior geometry), using caller's Vec
    /// capacity again; six nonindexed vertices per quad. Winding: CCW from outside.
    /// The fixed world bounds work and allocation independently of input files.
    pub fn mesh(&self,out:&mut Vec<Vertex>){
        // The renderer starts with an empty Vec and preserves its capacity.
        // Keep the original push growth behavior for arbitrary externally
        // preallocated capacities instead of changing their memory contract.
        let capacity=out.capacity();
        if capacity!=0&&(capacity<4||!capacity.is_power_of_two()){
            self.mesh_original(out);return
        }
        out.clear();
        let blocks=self.mesh_blocks();
        if blocks.iter().all(|&b|b==0){return}
        const W:usize=WIDTH as usize;
        const H:usize=HEIGHT as usize;
        const D:usize=DEPTH as usize;
        const PLANE:usize=W*D;
        for y in 0..H{for z in 0..D{
            let base=(y*D+z)*W;
            for x in 0..W{
                let i=base+x;let b=blocks[i]as usize;
                if b==0{continue}
                let mut faces=0u8;
                // The coordinate guard precedes every neighbor index; outside
                // the finite world remains air exactly as in get().
                if x==W-1||blocks[i+1]==0{faces|=1}
                if x==0||blocks[i-1]==0{faces|=2}
                if y==H-1||blocks[i+PLANE]==0{faces|=4}
                if y==0||blocks[i-PLANE]==0{faces|=8}
                if z==D-1||blocks[i+W]==0{faces|=16}
                if z==0||blocks[i-W]==0{faces|=32}
                while faces!=0{
                    // Lowest bit first preserves exact face/triangle order.
                    let f=faces.trailing_zeros()as usize;faces&=faces-1;
                    let face=&FACES[f];let color=FACE_COLORS[b][f];
                    // Match the original first four-slot Vec growth seed.
                    // Appending six vertices together reduces hot push checks.
                    if out.capacity()==0{out.reserve(4)}
                    let quad=[0,1,2,0,2,3].map(|c|{
                        let [u,v,w]=face.corners[c];
                        Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color}
                    });
                    out.extend_from_slice(&quad);
                }
            }
        }}
    }

    // Cold compatibility fallback for unusual caller-owned capacity.
    #[inline(never)]
    fn mesh_original(&self,out:&mut Vec<Vertex>){
        out.clear();
        for y in 0..HEIGHT {
            for z in 0..DEPTH {
                for x in 0..WIDTH {
                    let b=self.blocks[index(x,y,z)];
                    if b==0{continue;}
                    let base=PALETTE[b as usize];
                    for face in &FACES {
                        let [dx,dy,dz]=face.normal;
                        if self.get(x+dx,y+dy,z+dz)!=0{continue;}
                        let brightness=face.brightness;
                        let color=[base[0]*brightness,base[1]*brightness,base[2]*brightness];
                        for c in [0,1,2,0,2,3]{
                            let [u,v,w]=face.corners[c];
                            out.push(Vertex{position:[x as f32+u,y as f32+v,z as f32+w],color});
                        }
                    }
                }
            }
        }
    }
    /// Fixed 12,304-byte little-endian binary format. Each byte packs two IDs
    /// into nibbles. Header: "VXL1", version=1, width, height, depth, seed:u32.
    /// CRC-32/ISO-HDLC trailer covers header+payload; detects accidental
    /// corruption, not cryptographic tampering. No paths, timestamps or assets.
    pub fn save(&self)->Vec<u8>{
        let mut out=Vec::with_capacity(SAVE_BYTES);
        out.extend_from_slice(b"VXL1");
        out.extend_from_slice(&[1,WIDTH as u8,HEIGHT as u8,DEPTH as u8]);
        out.extend_from_slice(&self.seed.to_le_bytes());
        for pair in self.blocks.chunks_exact(2){out.push(pair[0]|(pair[1]<<4));}
        let sum=crc32(&out);
        out.extend_from_slice(&sum.to_le_bytes());
        out
    }
    /// Fixed-length, exact-version load; never reserve from a claimed length
    /// or accept trailing data. Validate CRC and every ID before allocation.
    pub fn load(bytes:&[u8])->Result<Self,&'static str>{
        if bytes.len()!=SAVE_BYTES{return Err("length");}
        if &bytes[..4]!=b"VXL1"||bytes[4..8]!=[1,WIDTH as u8,HEIGHT as u8,DEPTH as u8]{return Err("header");}
        let end=HEADER+PACKED;
        let expected=u32::from_le_bytes(bytes[end..].try_into().map_err(|_|"checksum")?);
        if crc32(&bytes[..end])!=expected{return Err("checksum");}
        let payload=&bytes[HEADER..end];
        if payload.iter().any(|&v| (v&0x0f)>MAX_BLOCK||(v>>4)>MAX_BLOCK){return Err("block");}
        let seed=u32::from_le_bytes(bytes[8..HEADER].try_into().map_err(|_|"header")?);
        let mut blocks=Vec::with_capacity(VOLUME);
        for &v in payload{blocks.push(v&0x0f);blocks.push(v>>4);}
        // Revision is process-local. Consumers replacing a World must refresh
        // their mesh/cache independently; this format does not persist revisions.
        Ok(Self{blocks,seed,revision:1,chunk_revisions:[1;CHUNK_COUNT]})
    }
}
#[inline] fn in_bounds(x:i32,y:i32,z:i32)->bool{
    (x as u32)<WIDTH as u32&&(y as u32)<HEIGHT as u32&&(z as u32)<DEPTH as u32
}
#[inline] fn index(x:i32,y:i32,z:i32)->usize{
    ((y*DEPTH+z)*WIDTH+x)as usize
}
fn hash(seed:u32,x:i32,z:i32)->u32{
    let mut h=seed^(x as u32).wrapping_mul(0xb529_7a4d)^(z as u32).wrapping_mul(0x68e3_1da4);
    h^=h>>16;h=h.wrapping_mul(0x7feb_352d);h^=h>>15;h=h.wrapping_mul(0x846c_a68b);h^(h>>16)
}
fn terrain_height(seed:u32,x:i32,z:i32)->i32{
    let (gx,gz,fx,fz)=(x/8,z/8,x%8,z%8);
    let h=|i,j| (hash(seed,i,j)%7)as i32;
    let a=h(gx,gz)*(8-fx)+h(gx+1,gz)*fx;
    let b=h(gx,gz+1)*(8-fx)+h(gx+1,gz+1)*fx;
    4+(a*(8-fz)+b*fz+32)/64
}
fn crc32(bytes:&[u8])->u32{
    let mut s=!0u32;
    for &b in bytes{
        s^=u32::from(b);
        for _ in 0..8{s=(s>>1)^(0xedb8_8320&0u32.wrapping_sub(s&1));}
    }
    !s
}
// Opaque original palette in sRGB-like display RGB; flat directional shading.
const PALETTE:[[f32;3];7]=[
    [0.0,0.0,0.0],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],
    [0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],
];
struct Face{normal:[i32;3],corners:[[f32;3];4],brightness:f32}
const FACES:[Face;6]=[
    Face{normal:[1,0,0],corners:[[1.,0.,0.],[1.,1.,0.],[1.,1.,1.],[1.,0.,1.]],brightness:0.79},
    Face{normal:[-1,0,0],corners:[[0.,0.,1.],[0.,1.,1.],[0.,1.,0.],[0.,0.,0.]],brightness:0.66},
    Face{normal:[0,1,0],corners:[[0.,1.,1.],[1.,1.,1.],[1.,1.,0.],[0.,1.,0.]],brightness:1.0},
    Face{normal:[0,-1,0],corners:[[0.,0.,0.],[1.,0.,0.],[1.,0.,1.],[0.,0.,1.]],brightness:0.53},
    Face{normal:[0,0,1],corners:[[1.,0.,1.],[1.,1.,1.],[0.,1.,1.],[0.,0.,1.]],brightness:0.72},
    Face{normal:[0,0,-1],corners:[[0.,0.,0.],[0.,1.,0.],[1.,1.,0.],[1.,0.,0.]],brightness:0.86},
];
// Original palette × original face brightness, evaluated once by Rust's
// const f32 arithmetic. The independent oracle verifies every emitted bit.
const fn face_colors()->[[[f32;3];6];7]{
    let mut result=[[[0.;3];6];7];let mut b=0;
    while b<7{let mut f=0;while f<6{let mut c=0;while c<3{
        result[b][f][c]=PALETTE[b][c]*FACES[f].brightness;c+=1
    }f+=1}b+=1}result
}
const FACE_COLORS:[[[f32;3];6];7]=face_colors();

#[cfg(test)]
mod tests {
    use super::*;
    fn empty()->World{World{blocks:vec![0;VOLUME],seed:0,revision:1,chunk_revisions:[1;CHUNK_COUNT]}}
    fn cross(a:[f32;3],b:[f32;3])->[f32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
    fn sub(a:[f32;3],b:[f32;3])->[f32;3]{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
    #[test]
    fn spawn_and_determinism(){
        for seed in [0,1,2,0x1234_5678,u32::MAX]{
            let w=World::new(seed);assert_eq!(w.save(),World::new(seed).save());
            for x in WIDTH/2-3..=WIDTH/2+3{for z in DEPTH/2-3..=DEPTH/2+3{
                assert_eq!(w.get(x,6,z),1);for y in 7..HEIGHT{assert_eq!(w.get(x,y,z),0);}
            }}
            assert!(w.blocks.iter().all(|&b|b<=MAX_BLOCK));
        }
        assert_ne!(World::new(1).save(),World::new(2).save());
    }
    #[test]fn edit_and_bounds(){
        let mut w=empty();let rev=w.revision();
        for &(x,y,z) in &[(-1,0,0),(0,-1,0),(0,0,-1),(WIDTH,1,1),(1,HEIGHT,1),(1,1,DEPTH),(i32::MIN,0,i32::MAX)]{
           assert_eq!(w.get(x,y,z),0);assert!(!w.set(x,y,z,1));
        }
        assert!(!w.set(0,0,0,7));assert!(!w.set(0,0,0,255));assert!(!w.set(0,0,0,0));assert_eq!(w.revision(),rev);
        assert!(w.set(0,0,0,1));assert_eq!(w.get(0,0,0),1);assert_eq!(w.revision(),rev+1);
        assert!(!w.set(0,0,0,1));assert!(w.set(0,0,0,0));assert_eq!(w.revision(),rev+2);
    }
    #[test]fn exact_chunk_dirty_boundaries(){
        // Exhaustively cover each X/Z coordinate, both edits at Y=0 and Y=23.
        // Independent oracle uses the edited cell and its valid face neighbors.
        let mut w=empty();
        assert_eq!(w.chunk_revisions,[1;CHUNK_COUNT]);
        for y in [0,HEIGHT-1]{
            for z in 0..DEPTH {for x in 0..WIDTH{
                let mut dirty=[false;CHUNK_COUNT];
                for (a,b) in [(x,z),(x-1,z),(x+1,z),(x,z-1),(x,z+1)]{
                    if (0..WIDTH).contains(&a)&&(0..DEPTH).contains(&b){
                        dirty[(a/16+2*(b/16))as usize]=true;
                    }
                }
                let before=w.chunk_revisions;let global=w.revision();
                assert!(w.set(x,y,z,3));
                let expected=std::array::from_fn(|i|before[i]+u64::from(dirty[i]));
                assert_eq!(w.chunk_revisions,expected,"dirty mismatch at {x},{y},{z}");
                assert_eq!(w.revision(),global+1);
                assert!(!w.set(x,y,z,3));assert_eq!(w.chunk_revisions,expected);
                assert_eq!(w.revision(),global+1);
            }}
        }
        assert_eq!(w.chunk_revision(CHUNK_COUNT),None);
        assert_eq!(w.chunk_revision(usize::MAX),None);
    }
    #[test]fn chunk_noops_wrap_and_load(){
        let mut w=empty();
        for (x,y,z,b) in [(-1,0,0,1),(0,-1,0,1),(0,0,-1,1),(32,0,0,1),(0,24,0,1),(0,0,32,1),(16,16,16,7),(0,0,0,0)]{
            assert!(!w.set(x,y,z,b));
        }
        assert_eq!(w.chunk_revisions,[1;CHUNK_COUNT]);
        assert!(w.set(15,0,15,1));assert_eq!(w.chunk_revisions,[2,2,2,1]);
        assert!(w.set(16,0,16,1));assert_eq!(w.chunk_revisions,[2,3,3,2]);
        let bytes=w.save();
        let loaded=World::load(&bytes).unwrap();
        assert_eq!(loaded.revision(),1);assert_eq!(loaded.chunk_revisions,[1;CHUNK_COUNT]);
        assert_eq!(loaded.save(),bytes);assert_eq!(loaded.get(15,0,15),1);
        w.revision=u64::MAX;w.chunk_revisions=[u64::MAX;CHUNK_COUNT];
        assert!(w.set(15,0,15,2));
        assert_eq!(w.revision(),0);assert_eq!(w.chunk_revisions,[0,0,0,u64::MAX]);
    }
    #[test]fn exact_faces_and_winding(){
        let mut w=empty();let mut m=Vec::new();w.mesh(&mut m);assert!(m.is_empty());
        w.set(4,5,6,2);w.mesh(&mut m);assert_eq!(m.len(),36);
        let center=[4.5,5.5,6.5];
        for t in m.chunks_exact(3){
            let e1=sub(t[1].position,t[0].position);let e2=sub(t[2].position,t[0].position);let n=cross(e1,e2);
            let o=sub(t[0].position,center);let dot=n[0]*o[0]+n[1]*o[1]+n[2]*o[2];
            assert_eq!(dot,0.5);assert!(t.iter().all(|v|v.color.iter().all(|&v|(0.0..=1.0).contains(&v))));
        }
        w.set(5,5,6,2);w.mesh(&mut m);assert_eq!(m.len(),60);
        w.blocks.fill(1);w.mesh(&mut m);
        assert_eq!(m.len(),(2*(WIDTH*HEIGHT+WIDTH*DEPTH+HEIGHT*DEPTH)*6)as usize);
        let cap=m.capacity();w.blocks.fill(0);w.mesh(&mut m);assert_eq!(m.capacity(),cap);assert_eq!(m.len(),0);
    }
    #[test]fn checked_roundtrip(){
        assert_eq!(crc32(b"123456789"),0xcbf4_3926);
        let mut w=World::new(91);w.set(1,23,31,6);w.set(16,6,16,0);let bytes=w.save();
        assert_eq!(bytes.len(),SAVE_BYTES);let w2=World::load(&bytes).unwrap();assert_eq!(w2.blocks,w.blocks);assert_eq!(w2.save(),bytes);
        for cut in [0,1,11,12,SAVE_BYTES-1]{assert!(World::load(&bytes[..cut]).is_err());}
        let mut bad=bytes.clone();bad.push(0);assert!(World::load(&bad).is_err());
        for i in [0,4,5,9,HEADER,777,SAVE_BYTES-1]{let mut bad=bytes.clone();bad[i]^=1;assert!(World::load(&bad).is_err());}
        let mut bad=bytes.clone();bad[HEADER]=0x7f;let pos=SAVE_BYTES-4;let crc=crc32(&bad[..pos]);bad[pos..].copy_from_slice(&crc.to_le_bytes());assert!(matches!(World::load(&bad),Err("block")));
    }
}
