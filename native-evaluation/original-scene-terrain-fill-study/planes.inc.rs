// Original independent 16x16 descriptor + contiguous planes; one 256B
// descriptor array, uniform bands. No heap or external coordinate API.
    #[inline]
    pub(crate) fn descriptor(bx:u8,bz:u8,h:u32)->u8{
        let corridor=(10..=14).contains(&bz);
        let height=if corridor{13+bx/4}else{12+(h%3)as u8};
        let role=if corridor{1}else if bx==10&&(bz%8)==2{2}else if bx==5&&bz==25{3}else{0};
        height|(role<<5)
    }
    #[inline]
    pub(crate) fn index(d:u8,ly:u8)->usize{
        let h=d&31;let role=d>>5;
        if ly<h-2{3}else if ly<h{2}else if ly==h{if role==1{4}else{1}}
        else if role==2&&ly<=h+4{7}else if role==3&&ly<=h+3{5}else{0}
    }
    #[inline]
    fn column(self,k:Key,x:usize,z:usize)->u8{
        let gx=k.x*16+x as i32;let gz=k.z*16+z as i32;
        let bz=(k.z.rem_euclid(2)*16+z as i32)as u8;
        let h=(gx as u32).wrapping_mul(0x9e3779b1)^(gz as u32).wrapping_mul(0x85ebca77)^self.seed;
        Self::descriptor(x as u8,bz,h)
    }
    pub(crate) fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        let ybase=(k.y.rem_euclid(2)*16)as u8;
        let(lo,hi)=if ybase==0{out[..10*256].fill(self.ids[3]);(10,16)}
            else{out[3*256..].fill(self.ids[0]);(0,3)};
        let mut desc=[0u8;256];
        for (z,row) in desc.chunks_exact_mut(16).enumerate(){
            for (x,d) in row.iter_mut().enumerate(){*d=self.column(k,x,z);}
        }
        for yy in lo..hi{
            let ly=ybase+yy as u8;
            for (o,&d) in out[yy*256..(yy+1)*256].iter_mut().zip(&desc){
                *o=self.ids[Self::index(d,ly)];
            }
        }
    }
