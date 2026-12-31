// SPDX-License-Identifier: Apache-2.0
// Appended only to the separately generated frozen mesh module.
impl Anchor {
    pub fn from_local_min(frame:Frame)->R<Self>{
        // First validate the existing supported contiguous frame.
        let _=Self::new(frame)?;
        let key=frame.keys().next().ok_or(Error::Missing)?;
        let a=Self{frame,key};
        for k in frame.keys(){let o=a.offset(k)?;if o.iter().any(|&v|v<0.){return Err(Error::Invariant)}}
        Ok(a)
    }
}
