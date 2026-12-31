    /// Exact bounded body boolean, no retained occupancy or stale slice.
    /// Group bounded body seam intersections, otherwise original fallback.
    #[inline]fn collision_box(&self,min:Cell,max:Cell)->bool{
        // Original empty inclusive loop is false. For nonempty outside
        // region, every nonlocal cell returns the solid Barrier predicate.
        if (0..3).any(|i|min[i]>max[i]){return false}
        let ext=self.frame.extent();
        if (0..3).any(|i|min[i]<0||max[i]>=ext[i]){return true}
        let sm=min.map(|v|v>>4);let sx=max.map(|v|v>>4);
        if sm!=sx{
            // Actual body intervals (at most 2x3x2 cells) span at most
            // two sections per axis. For larger diagnostic requests keep
            // original scalar order. For small seam boxes, exact disjoint
            // section intersections cover every cell once, at most eight
            // committed sections; order of a pure boolean OR may differ.
            if (0..3).any(|i|sx[i]-sm[i]>1){return controller::collision_box_scalar(self,min,max)}
            let base=self.frame.anchor().map(|a|a.div_euclid(16));
            for xx in sm[0]..=sx[0]{for yy in sm[1]..=sx[1]{for zz in sm[2]..=sx[2]{
                let k=Key{x:base[0]+xx,y:base[1]+yy,z:base[2]+zz};
                let Some(raw)=self.owner.committed_section_for_body(k)else{return true};
                let start=[xx*16,yy*16,zz*16];
                let lo:[usize;3]=std::array::from_fn(|i|(min[i].max(start[i])-start[i])as usize);
                let hi:[usize;3]=std::array::from_fn(|i|(max[i].min(start[i]+15)-start[i])as usize);
                for x in lo[0]..=hi[0]{for y in lo[1]..=hi[1]{for z in lo[2]..=hi[2]{
                    if raw[x+16*z+256*y]!=self.policy.air{return true}
                }}}
            }}}
            return false
        }
        // Local frame anchor is a whole aligned signed section. Both
        // endpoints within the same section imply all box cells inside it.
        let anchor=self.frame.anchor();
        let k=Key{x:anchor[0].div_euclid(16)+(min[0]>>4),
                  y:anchor[1].div_euclid(16)+(min[1]>>4),
                  z:anchor[2].div_euclid(16)+(min[2]>>4)};
        // Always resolve actual current committed exact key, no cached
        // pointer or staged view; absence is Barrier, never air.
        let Some(raw)=self.owner.committed_section_for_body(k)else{return true};
        let lo=min.map(|v|(v&15)as usize);let hi=max.map(|v|(v&15)as usize);
        // The precise original boolean classification is false iff
        // raw == policy.air, including unknown raw0/unsupported as solid
        // for collision only; original ray classification unmodified.
        for x in lo[0]..=hi[0]{for y in lo[1]..=hi[1]{for z in lo[2]..=hi[2]{
            if raw[x+16*z+256*y]!=self.policy.air{return true}
        }}}
        false
    }
