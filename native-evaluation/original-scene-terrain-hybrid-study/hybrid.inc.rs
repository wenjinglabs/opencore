// Independent exact hybrid: odd band is air + sparse authored patches;
// even band is rock + air + noncorridor columns + repeated corridor row.
// Validated SectionKey callers only; zero new heap, one 32B row scratch.
    #[inline]
    fn height(self,k:Key,x:usize,z:usize)->usize{
        let gx=k.x*16+x as i32;let gz=k.z*16+z as i32;
        let h=(gx as u32).wrapping_mul(0x9e3779b1)^(gz as u32).wrapping_mul(0x85ebca77)^self.seed;
        12+(h%3)as usize
    }
    pub(crate) fn cells(self,k:Key,out:&mut [u16;HOT_CELLS]){
        let odd_y=k.y.rem_euclid(2)!=0;
        let odd_z=k.z.rem_euclid(2)!=0;
        let air=self.ids[0];let fill=self.ids[2];let rock=self.ids[3];let grit=self.ids[4];
        if odd_y{
            // ly16..31: only corridor height16 surface and authored
            // decorations can be non-air; all other columns have h<=14.
            out.fill(air);
            if !odd_z{
                for z in 10..=14{out[z*16+12..z*16+16].fill(grit);}
                let n=self.height(k,10,2)-11; // amber ly16..h+4 incl
                for y in 0..n{out[y*256+2*16+10]=self.ids[7];}
            }else{
                for z in [2,10]{
                    let n=self.height(k,10,z)-11;
                    for y in 0..n{out[y*256+z*16+10]=self.ids[7];}
                }
                let n=self.height(k,5,9)-12; // column ly16..h+3 incl
                for y in 0..n{out[y*256+9*16+5]=self.ids[5];}
            }
            return
        }
        // ly0..15. Initialize guaranteed bottom and all remaining air.
        out[..10*256].fill(rock);out[10*256..].fill(air);
        for z in 0..16{
            if !odd_z&&(10..=14).contains(&z){continue}
            for x in 0..16{
                let h=self.height(k,x,z);let i=z*16+x;
                // h=12..14; all writes are in variable ly10..14;
                // y below h-2 rock, h-2 and h-1 fill, h surface.
                if h>=13{out[10*256+i]=rock;}if h==14{out[11*256+i]=rock;}
                out[(h-2)*256+i]=fill;out[(h-1)*256+i]=fill;out[h*256+i]=self.ids[1];
            }
        }
        if !odd_z{
            // Corridor rows identical, four x groups heights 13..16.
            // Build one row per variable plane, then copy it to all five.
            let mut row=[air;16];
            for y in 10..16{
                for g in 0..4{let h=13+g;let raw=if y<h-2{rock}else if y<h{fill}else if y==h{grit}else{air};row[g*4..g*4+4].fill(raw);}
                for z in 10..=14{let start=y*256+z*16;out[start..start+16].copy_from_slice(&row);}
            }
            let h=self.height(k,10,2);
            for y in h+1..=(h+4).min(15){out[y*256+2*16+10]=self.ids[7];}
        }else{
            for z in [2,10]{let h=self.height(k,10,z);for y in h+1..=(h+4).min(15){out[y*256+z*16+10]=self.ids[7];}}
            let h=self.height(k,5,9);for y in h+1..=(h+3).min(15){out[y*256+9*16+5]=self.ids[5];}
        }
    }
