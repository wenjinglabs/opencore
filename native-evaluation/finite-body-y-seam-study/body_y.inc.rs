    /// Scalar first hit, then borrow only same-section or adjacent Y slabs.
    /// All other seams retain the original scalar x,y,z continuation.
    #[inline]fn collision_box(&self,min:Cell,max:Cell)->bool{
        // Empty inclusive box returns false before any world read.
        if (0..3).any(|i|min[i]>max[i]){return false}
        // Exact original first cell, including unsupported/missing barrier.
        // Common early-hit collision does not do section-shape setup.
        if self.collision_solid(min){return true}
        if min==max{return false}
        // The first cell is known air; any other nonlocal cell is Barrier.
        let ext=self.frame.extent();
        if (0..3).any(|i|min[i]<0||max[i]>=ext[i]){return true}
        let sx=min[0]>>4;let sz=min[2]>>4;
        let sy=min[1]>>4;let ey=max[1]>>4;
        if sx!=(max[0]>>4)||sz!=(max[2]>>4)||ey-sy>1{
            // Continue exactly the original scalar order, skipping only
            // the first known-air cell. Bounds above make z+1 safe.
            for x in min[0]..=max[0]{for y in min[1]..=max[1]{
                let z0=min[2]+i32::from(x==min[0]&&y==min[1]);
                for z in z0..=max[2]{if self.collision_solid([x,y,z]){return true}}
            }}
            return false
        }
        // A single X/Z section; one or two adjacent Y sections only.
        // No general 3D intersection setup or retained cache.
        let lx=(min[0]&15)as usize;let hx=(max[0]&15)as usize;
        let lz=(min[2]&15)as usize;let hz=(max[2]&15)as usize;
        let anchor=self.frame.anchor();
        let bx=anchor[0].div_euclid(16)+sx;
        let by=anchor[1].div_euclid(16);
        let bz=anchor[2].div_euclid(16)+sz;
        for yy in sy..=ey{
            let first=yy==sy;
            let ly=if first{(min[1]&15)as usize}else{0};
            let hy=if yy==ey{(max[1]&15)as usize}else{15};
            // The first slab may contain only the known-air first cell.
            if first&&lx==hx&&ly==hy&&lz==hz{continue}
            let k=Key{x:bx,y:by+yy,z:bz};
            let Some(raw)=self.owner.committed_section_for_body(k)else{return true};
            for x in lx..=hx{for y in ly..=hy{
                let z0=lz+usize::from(first&&x==lx&&y==ly);
                for z in z0..=hz{
                    if raw[x+16*z+256*y]!=self.policy.air{return true}
                }
            }}
        }
        false
    }
