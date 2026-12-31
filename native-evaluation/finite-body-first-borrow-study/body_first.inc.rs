    /// Borrow first current section once; only same-X/Z, adjacent Y.
    /// Other seams keep original scalar whole box without extra queries.
    #[inline]fn collision_box(&self,min:Cell,max:Cell)->bool{
        if (0..3).any(|i|min[i]>max[i]){return false}
        let sx=min[0]>>4;let sz=min[2]>>4;
        let sy=min[1]>>4;let ey=max[1]>>4;
        if sx!=(max[0]>>4)||sz!=(max[2]>>4)||ey-sy>1{
            return controller::collision_box_scalar(self,min,max)
        }
        let ext=self.frame.extent();
        if (0..3).any(|i|min[i]<0||max[i]>=ext[i]){return true}
        let lx=(min[0]&15)as usize;let ly=(min[1]&15)as usize;
        let lz=(min[2]&15)as usize;
        let anchor=self.frame.anchor();
        let bx=anchor[0].div_euclid(16)+sx;
        let by=anchor[1].div_euclid(16)+sy;
        let bz=anchor[2].div_euclid(16)+sz;
        // One exact committed slice; no cached/staged pointer. Raw0/
        // unsupported/missing are solid by original pure predicate.
        let Some(raw)=self.owner.committed_section_for_body(Key{x:bx,y:by,z:bz})else{return true};
        if raw[lx+16*lz+256*ly]!=self.policy.air{return true}
        if min==max{return false}
        let hx=(max[0]&15)as usize;let hz=(max[2]&15)as usize;
        let hy=if ey==sy{(max[1]&15)as usize}else{15};
        // Exactly the ordered remainder of first row, other y rows
        // at first x, then all remaining x rows. No duplicate first read.
        // Low4 ranges ≤15, +1 ≤16 (empty inclusive loops valid).
        for z in lz+1..=hz{if raw[lx+16*z+256*ly]!=self.policy.air{return true}}
        for y in ly+1..=hy{for z in lz..=hz{if raw[lx+16*z+256*y]!=self.policy.air{return true}}}
        for x in lx+1..=hx{for y in ly..=hy{for z in lz..=hz{
            if raw[x+16*z+256*y]!=self.policy.air{return true}
        }}}
        if ey==sy{return false}
        // Adjacent upper Y section only, exact disjoint remainder.
        let Some(raw)=self.owner.committed_section_for_body(Key{x:bx,y:by+1,z:bz})else{return true};
        let hy=(max[1]&15)as usize;
        for x in lx..=hx{for y in 0..=hy{for z in lz..=hz{
            if raw[x+16*z+256*y]!=self.policy.air{return true}
        }}}
        false
    }
