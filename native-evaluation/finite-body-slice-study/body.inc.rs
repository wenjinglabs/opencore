    /// Exact bounded body boolean, no retained occupancy or stale slice.
    /// The original pure cell loop remains fallback for any seam.
    #[inline]fn collision_box(&self,min:Cell,max:Cell)->bool{
        // Original empty inclusive loop is false. For nonempty outside
        // region, every nonlocal cell returns the solid Barrier predicate.
        if (0..3).any(|i|min[i]>max[i]){return false}
        let ext=self.frame.extent();
        if (0..3).any(|i|min[i]<0||max[i]>=ext[i]){return true}
        if (0..3).any(|i|min[i]>>4!=max[i]>>4){
            return controller::collision_box_scalar(self,min,max)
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
