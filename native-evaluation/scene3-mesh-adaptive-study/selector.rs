// SPDX-License-Identifier: Apache-2.0
// Fixed bounded performance-only probe. Never an authority for unknown,
// outside halo, geometry or revision. Both branches use exact mesh paths.
#[inline]fn select_interior(c:&[u16;4096],p:&Palette)->bool{
    const COORD:[usize;4]=[2,6,10,14];let(mut opaque,mut same)=(0u8,0u8);
    for yi in 0..4{for zi in 0..4{for xi in 0..4{
        if (xi+yi+zi)&1!=0{continue}
        let i=COORD[yi]*256+COORD[zi]*16+COORD[xi];let raw=c[i];let id=p.classify(raw);
        // Unsupported sampled CENTER vetoes; no raw code assumed known.
        // Neighbors of a validated opaque center are only compared equal;
        // no neighbor classification or unsupported-as-air shortcut.
        match id{0=>continue,1..=7=>{},_=>return false}
        opaque+=1;
        if c[i+1]==raw&&c[i-1]==raw&&c[i+256]==raw&&c[i-256]==raw&&c[i+16]==raw&&c[i-16]==raw{same+=1}
    }}}
    opaque>=24&&same>=16
}
// All entry/owner/epoch/cap checks are inherited exactly in generated
// build_adaptive. Only dispatch after validated immutable Views changes.
#[cfg(neighbor_selector_test)]pub fn adaptive_choice(o:&PayloadOwner<'_>,p:&Palette,expected:&Signature)->R<bool>{
 if expected.policy!=p.fingerprint(){return Err(Error::Policy)}let v=views(o,p,expected.center.key)?;if v.signature!=*expected{return Err(Error::Stale)}Ok(select_interior(v.center.cells,p))
}
