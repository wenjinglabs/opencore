// SPDX-License-Identifier: Apache-2.0
//! Inspect one user-selected MCSR v1 section through the very same typed
//! storage/mesh code. Local, read-only diagnostic; no access to game STATE.
use typed_core_safe::{TypedCore,MeshMode,Status,CoreError};
use typed_core_safe::world::{SectionView,SECTION_BYTES,SECTION_CELLS,REGISTRY_VERSION,STATE_COUNT};

const REPORT_LEN:usize=92;
const HIST:usize=20;
const _:()=assert!(SECTION_BYTES==4120&&SECTION_CELLS==4096&&REGISTRY_VERSION==1&&STATE_COUNT==72);
type Report=[i32;REPORT_LEN];

fn empty(status:Status)->Report{
    let mut out=[-1;REPORT_LEN];
    out[0]=1;out[1]=status.code();out[6]=i32::from(REGISTRY_VERSION);out[7]=i32::from(STATE_COUNT);
    out
}

/// Status 0 for imported data, independent mesh status (16 if the shape/state
/// is outside the exact full-cube subset). All missing mesh values are -1,
/// never pretend an unsupported mesh is empty or silently approximate it.
fn inspect(bytes:&[u8])->Report{
    if bytes.len()!=SECTION_BYTES{return empty(Status::Length)}
    // One exact section and at most one dense backing; no adjacent sections
    // guessed as air, no externally retained handle and no world replacement.
    let mut core=match TypedCore::new(1,1){Ok(c)=>c,Err(e)=>return empty(Status::from(e))};
    if let Err(e)=core.import_mcsr(bytes){return empty(Status::from(e))}
    // The canonical MCSR loader already validated exact length/header/version,
    // CRC, aligned bounded origin and every state byte. Extract that validated
    // origin without re-decoding or copying all 4096 states a second time.
    let origin=std::array::from_fn(|i|i32::from_le_bytes(bytes[8+i*4..12+i*4].try_into().unwrap()));
    let mut out=empty(Status::Ok);
    out[3..6].copy_from_slice(&origin);
    out[8]=SECTION_CELLS as i32;
    let memory=core.memory();
    {
        let view=match core.section_view(origin){Ok(Some(v))=>v,_=>return empty(Status::Internal)};
        let dense=matches!(view,SectionView::Dense(_));
        if memory.sections!=1||memory.dense_sections!=usize::from(dense)
            ||memory.payload_bytes!=if dense{SECTION_CELLS}else{0}{return empty(Status::Internal)}
        out[12]=i32::from(dense);out[13]=memory.payload_bytes as i32;
        out[HIST..].fill(0);
        view.visit(|_,id|out[HIST+usize::from(id.byte())]+=1);
        if out[HIST..].iter().sum::<i32>()!=SECTION_CELLS as i32{return empty(Status::Internal)}
        out[9]=out[HIST..].iter().filter(|&&n|n>0).count() as i32;
        out[10]=out[HIST..HIST+3].iter().sum::<i32>();
        out[11]=SECTION_CELLS as i32-out[10];
    } // End the immutable borrow before building the reference mesh.
    match core.build_mesh(origin,MeshMode::Unit){
        Ok(info)=>{
            if info.quad_count>6*SECTION_CELLS||info.deferred_count>6*16*16{
                out[2]=Status::Internal.code();
            }else{
                out[2]=Status::Ok.code();out[14]=info.quad_count as i32;
                out[15]=info.deferred_count as i32;
            }
        }
        Err(CoreError::Unsupported(u))=>{
            out[2]=Status::Unsupported.code();
            out[16]=i32::from(u.state);out[17..20].copy_from_slice(&u.local);
        }
        Err(e)=>{out[2]=Status::from(e).code();}
    }
    out
}

/// Private engine-to-JNI bridge, not an exported dynamic C API.
/// Safety: dst points to exactly 92 writable contiguous i32 values and
/// does not alias the input. For exact nonnull src/len, the caller supplies
/// readable 4120 bytes for this synchronous invocation. JNI uses two
/// independent fixed-size stack arrays; no borrowed Java pointer persists.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_inspect_typed_section(src:*const u8,len:usize,dst:*mut i32,count:usize)->i32{
    if dst.is_null()||count!=REPORT_LEN{return 0}
    let report=if len!=SECTION_BYTES{empty(Status::Length)}
        else if src.is_null(){empty(Status::InvalidArgument)}
        else{
            let bytes=unsafe{std::slice::from_raw_parts(src,len)};
            std::panic::catch_unwind(||inspect(bytes)).unwrap_or_else(|_|empty(Status::Internal))
        };
    unsafe{std::ptr::copy_nonoverlapping(report.as_ptr(),dst,REPORT_LEN)};
    1
}
#[cfg(test)]
mod tests{
    use super::*;
    use typed_core_safe::world::{StateId,StateSection};
    fn fixture(origin:[i32;3],fill:u8,edits:&[(usize,u8)])->Vec<u8>{
        let mut ids=vec![StateId::from_byte(fill).unwrap();SECTION_CELLS];
        for &(i,id) in edits{ids[i]=StateId::from_byte(id).unwrap();}
        StateSection::new(origin,ids).unwrap().save()
    }
    fn at(x:usize,y:usize,z:usize)->usize{x+16*z+256*y}
    #[test]fn reference_exposure_unknown_faces_and_storage(){
        let rock=inspect(&fixture([-16,32,0],3,&[]));
        assert_eq!(&rock[..20],&[1,0,0,-16,32,0,1,72,4096,1,0,4096,0,0,0,1536,-1,-1,-1,-1]);
        assert_eq!(rock[HIST+3],4096);
        let air=inspect(&fixture([0;3],1,&[]));assert_eq!((air[10],air[11],air[14],air[15]),(4096,0,0,0));
        let dense=inspect(&fixture([0;3],0,&[(at(1,1,1),9),(at(0,0,0),3)]));
        assert_eq!((dense[9],dense[10],dense[11],dense[12],dense[13],dense[14],dense[15]),(3,4094,2,1,4096,9,3));
        assert_eq!((dense[HIST],dense[HIST+3],dense[HIST+9]),(4094,1,1));
    }
    #[test]fn unsupported_shape_is_not_empty_mesh(){
        for state in [7,8,12,39,40,63,64,71]{
            let got=inspect(&fixture([0;3],0,&[(at(4,7,12),state)]));
            assert_eq!((got[1],got[2],got[14],got[15]),(0,16,-1,-1));
            assert_eq!(&got[16..20],&[i32::from(state),4,7,12]);assert_eq!(got[HIST+usize::from(state)],1);
        }
    }
    fn crc_update(bytes:&mut [u8]){
        let end=bytes.len()-4;let mut s=!0u32;
        for &b in &bytes[..end]{s^=u32::from(b);for _ in 0..8{s=(s>>1)^(0xedb8_8320&0u32.wrapping_sub(s&1));}}
        bytes[end..].copy_from_slice(&(!s).to_le_bytes());
    }
    #[test]fn exact_import_rejections_and_ffi_limits(){
        let original=fixture([0;3],0,&[]);
        assert_eq!(inspect(&original[..original.len()-1]),empty(Status::Length));
        let mut m=original.clone();m[0]=0;assert_eq!(inspect(&m),empty(Status::Header));
        let mut m=original.clone();m[20]^=1;assert_eq!(inspect(&m),empty(Status::Checksum));
        let mut m=original.clone();m[20]=255;crc_update(&mut m);assert_eq!(inspect(&m),empty(Status::State));
        let mut m=original.clone();m[8]=1;crc_update(&mut m);assert_eq!(inspect(&m),empty(Status::Origin));
        let mut sentinel=[123;REPORT_LEN];
        assert_eq!(unsafe{voxel_inspect_typed_section(original.as_ptr(),SECTION_BYTES,sentinel.as_mut_ptr(),REPORT_LEN-1)},0);
        assert!(sentinel.iter().all(|&v|v==123));
        assert_eq!(unsafe{voxel_inspect_typed_section(std::ptr::null(),SECTION_BYTES,sentinel.as_mut_ptr(),REPORT_LEN)},1);
        assert_eq!(sentinel,empty(Status::InvalidArgument));
        assert_eq!(unsafe{voxel_inspect_typed_section(original.as_ptr(),SECTION_BYTES,sentinel.as_mut_ptr(),REPORT_LEN)},1);
        assert_eq!(sentinel,inspect(&original));
    }
}
