// Geometry-only exact committed 3D local lookup; no payload or pointer cache.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct LocalRing{
    owner_id:u64,frame:Frame,base:[i32;3],extent:[u32;3],
    xs:[u16;7],ys:[u16;8],zs:[u16;7],
}
impl PayloadOwner<'_>{
    pub(crate) fn local_ring(&self)->LocalRing{
        let f=self.frame();let side=f.shape.side();let height=i32::from(f.shape.h);
        let r=i32::from(f.shape.r);let base=[f.x-r,f.y,f.z-r];
        let mut map=LocalRing{owner_id:self.window.owner_id,frame:f,base,extent:[(side*16)as u32,(height*16)as u32,(side*16)as u32],xs:[0;7],ys:[0;8],zs:[0;7]};
        for i in 0..side as usize{
            map.xs[i]=(base[0]+i as i32).rem_euclid(side)as u16;
            map.zs[i]=((base[2]+i as i32).rem_euclid(side)*side)as u16;
        }
        for i in 0..height as usize{map.ys[i]=((base[1]+i as i32).rem_euclid(height)*side*side)as u16;}
        map
    }
    #[inline]pub(crate) fn block_local_ring(&self,map:&LocalRing,c:[i32;3])->Option<u16>{
        // Map tied to exact owner and current committed frame. Frame
        // comparator deliberately does not use edit epoch: map describes
        // geometry only; all live cells read directly, no staged exposure.
        if map.owner_id!=self.window.owner_id||map.frame!=self.window.frame{return None}
        let [x,y,z]=c.map(|v|v as u32);
        if x>=map.extent[0]||y>=map.extent[1]||z>=map.extent[2]{return None}
        let (sx,sy,sz)=((x>>4)as usize,(y>>4)as usize,(z>>4)as usize);
        let slot=usize::from(map.xs[sx])+usize::from(map.ys[sy])+usize::from(map.zs[sz]);
        let hot=self.hot.get(slot)?.as_ref()?;
        // Retain actual current exact signed slot-key validation, not just
        // a toroidal array lookup (otherwise wrong section can alias).
        let key=Key{x:map.base[0]+sx as i32,y:map.base[1]+sy as i32,z:map.base[2]+sz as i32};
        if hot.key!=key{return None}
        let i=((x&15)+((z&15)<<4)+((y&15)<<8))as usize;
        Some(hot.cells[i])
    }
}
