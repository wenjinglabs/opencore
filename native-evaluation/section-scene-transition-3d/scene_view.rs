// SPDX-License-Identifier: Apache-2.0
//! One immutable committed scene bundle: owner, local min anchor, actual
//! shared controller projection. No caller-provided pose/matrix/anchor.
use super::*;
use crate::{mesh3::Anchor,owner::PayloadOwner};
pub(crate) struct SceneView<'s,'r>{
    owner:&'s PayloadOwner<'r>,anchor:Anchor,matrix:[f32;16],
}
impl<'s,'r> SceneView<'s,'r>{
    pub(crate) fn owner(&self)->&PayloadOwner<'r>{self.owner}
    pub(crate) fn anchor(&self)->&Anchor{&self.anchor}
    pub(crate) fn matrix(&self)->&[f32;16]{&self.matrix}
}
impl<'r> WindowSession<'r>{
    pub(crate) fn scene_view(&self,width:i32,height:i32)->Result<SceneView<'_,'r>,&'static str>{
        if width<=0||height<=0||width>8192||height>8192{return Err("scene size")}
        let owner=self.game.world.owner.committed_owner_for_scene();
        let frame=owner.frame();let local=LocalFrame::from_frame(frame);
        if local!=self.game.world.frame||!self.clear_body(){return Err("scene pose/frame")}
        let anchor=Anchor::from_local_min(frame).map_err(|_|"scene anchor")?;
        let k=anchor.key();
        if !anchor.matches(frame)||[k.x*16,k.y*16,k.z*16]!=local.anchor(){return Err("scene min mismatch")}
        let matrix=self.game.view_projection(width as f32/height as f32);
        if !matrix.iter().all(|v|v.is_finite()){return Err("scene projection")}
        Ok(SceneView{owner,anchor,matrix})
    }
}
