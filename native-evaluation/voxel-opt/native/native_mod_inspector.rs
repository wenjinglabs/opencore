// SPDX-License-Identifier: Apache-2.0
//! Read-only inspection of exactly one bounded original declarative NMOD1 file.
//! Reuse the frozen manifest/registry sources; no mutable game state or I/O.
#[allow(dead_code)]
#[path="../../native-mod-manifest/manifest.rs"]
mod manifest;
use manifest::{Error,Pack};

const MAX_INPUT:usize=manifest::MAX_PACKAGE_BYTES;
const HEADER:usize=84;
const MIN_REPORT:usize=HEADER+10;
const MAX_REPORT:usize=HEADER+10+48+17+512+96+96; // 863
const _:()=assert!(MAX_INPUT==65536&&MAX_REPORT==863);
const _:()=assert!(manifest::registry::REGISTRY_VERSION==2&&manifest::registry::BUILTIN_COUNT==115);

fn code(e:Error)->u16{
    use Error::*;
    // Stable diagnostic codes, not enum discriminants/debug strings.
    match e{
        Limit=>3,Header=>4,Name=>5,Namespace=>6,Version=>7,Malformed=>8,Number=>9,
        UnsupportedRecord=>10,UnsupportedBehavior=>11,DuplicatePackage=>12,
        DuplicateDependency=>13,DependencyMissing=>14,DependencyVersion=>15,
        DependencyCycle=>16,DuplicateBlock=>17,DuplicateState=>18,UnknownBlock=>19,
        MissingBlockState=>20,DuplicateItem=>21,UnknownItem=>22,DuplicateRecipe=>23,
        RecipeConflict=>24,RecipeCycle=>25,Count=>26,UndeclaredDependency=>27,
        PackMismatch=>28,Registry(_)=>29,
    }
}
struct Report{bytes:[u8;MAX_REPORT],len:usize}
impl Report{
    fn empty(status:u16)->Self{
        let mut bytes=[0;MAX_REPORT];
        bytes[..4].copy_from_slice(b"NMI1");
        bytes[4..6].copy_from_slice(&status.to_le_bytes());
        bytes[6..8].copy_from_slice(&u16::from(manifest::registry::REGISTRY_VERSION).to_le_bytes());
        bytes[8..10].copy_from_slice(&manifest::registry::BUILTIN_COUNT.to_le_bytes());
        // Error has all counts/hash/text empty and five zero length fields.
        Self{bytes,len:MIN_REPORT}
    }
    fn u16(&mut self,at:usize,value:usize)->Option<()>{
        self.bytes.get_mut(at..at+2)?.copy_from_slice(&u16::try_from(value).ok()?.to_le_bytes());Some(())
    }
}
fn success(pack:&Pack)->Option<Report>{
    let registry=pack.registry();
    let extensions=registry.len().checked_sub(usize::from(manifest::registry::BUILTIN_COUNT))?;
    let items=pack.items().len();let recipes=pack.recipes().len();
    if pack.package_order().len()!=1||pack.canonical_packages().len()!=1||
        extensions>manifest::MAX_STATES||items>manifest::MAX_ITEMS||recipes>manifest::MAX_RECIPES{return None}
    let id=pack.package_order().first()?.as_str();
    // Frozen parser already validated and canonicalized every field. Use
    // canonical header for version (not a redundant parser of untrusted input).
    let header=pack.canonical_packages().first()?.lines().next()?;
    let mut h=header.split('\t');
    if h.next()!=Some("NMOD1")||h.next()!=Some(id){return None}
    let version=h.next()?;
    if h.next().is_some(){return None}
    let first_state=if extensions==0{""}else{
        registry.canonical(registry.from_raw(manifest::registry::EXTENSION_START)?)?
    };
    let first_item=pack.items().first().map_or("",|v|v.name.as_str());
    let first_recipe=pack.recipes().first().map_or("",|v|v.name.as_str());
    let mut out=Report::empty(0);
    out.u16(10,extensions)?;out.u16(12,items)?;out.u16(14,recipes)?;out.u16(16,1)?;
    out.bytes[20..52].copy_from_slice(&registry.fingerprint());
    out.bytes[52..84].copy_from_slice(&pack.fingerprint());
    let mut at=HEADER;
    for (s,max) in [(id,48),(version,17),(first_state,512),(first_item,96),(first_recipe,96)]{
        if s.len()>max||!s.bytes().all(|b|b.is_ascii_graphic()||b==b'\t'){return None}
        out.u16(at,s.len())?;at+=2;
        out.bytes.get_mut(at..at+s.len())?.copy_from_slice(s.as_bytes());at+=s.len();
    }
    out.len=at;Some(out)
}
fn inspect(data:&[u8])->Report{
    if data.is_empty()||data.len()>MAX_INPUT{return Report::empty(1)}
    if !data.is_ascii(){return Report::empty(2)}
    let text=match std::str::from_utf8(data){Ok(v)=>v,Err(_)=>return Report::empty(2)};
    // Exactly one package. Missing dependency is a validation failure, never
    // looked up, downloaded, installed or implicitly supplied from the game.
    match manifest::assemble(&[text]){
        Ok(pack)=>success(&pack).unwrap_or_else(||Report::empty(30)),
        Err(e)=>Report::empty(code(e)),
    } // Full temporary Pack and registry drop before returning; no handles.
}
/// Private C ABI to JNI fixed output array. Input cap checked before deref.
/// Safety: caller supplies dst writable cap=863 independent of src. For a
/// nonnull nonempty input within cap, src is readable for len bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn voxel_inspect_native_mod(src:*const u8,len:usize,dst:*mut u8,cap:usize)->usize{
    if dst.is_null()||cap!=MAX_REPORT{return 0}
    let r=if len==0||len>MAX_INPUT{Report::empty(1)}
        else if src.is_null(){Report::empty(30)}
        else{std::panic::catch_unwind(||inspect(unsafe{std::slice::from_raw_parts(src,len)})).unwrap_or_else(|_|Report::empty(30))};
    unsafe{std::ptr::copy_nonoverlapping(r.bytes.as_ptr(),dst,r.len)};
    r.len
}

#[cfg(test)]
mod tests{
    use super::*;
    const DEMO:&[u8]=include_bytes!("../../native-mod-manifest/samples/native-demo.nmod");
    fn u16(r:&Report,i:usize)->u16{u16::from_le_bytes(r.bytes[i..i+2].try_into().unwrap())}
    fn hex(s:&[u8])->String{s.iter().map(|v|format!("{v:02x}")).collect()}
    fn texts(r:&Report)->Vec<&str>{
        let mut at=HEADER;let mut v=Vec::new();for _ in 0..5{
            let n=u16(r,at)as usize;at+=2;v.push(std::str::from_utf8(&r.bytes[at..at+n]).unwrap());at+=n;
        }assert_eq!(r.len,at);v
    }
    fn fail(data:&[u8],status:u16){
        let r=inspect(data);assert_eq!(r.len,MIN_REPORT);assert_eq!(u16(&r,4),status);
        assert_eq!(u16(&r,6),2);assert_eq!(u16(&r,8),115);assert!(r.bytes[10..r.len].iter().all(|v|*v==0));
    }
    #[test]fn exact_demo_identity_and_empty_samples(){
        let r=inspect(DEMO);assert_eq!([u16(&r,4),u16(&r,6),u16(&r,8),u16(&r,10),u16(&r,12),u16(&r,14),u16(&r,16)],[0,2,115,2,2,1,1]);
        assert_eq!(hex(&r.bytes[20..52]),"a63d3734c68f4c134175b3fc3809c35680bdf01b559a274183f15a76d99fedfd");
        assert_eq!(hex(&r.bytes[52..84]),"09d92d4377e8432e875427b10da6f8d7948c867cddf69422a4fc772b137a5c27");
        assert_eq!(texts(&r),["native_demo","1.0.0","native_demo:amber_tile\tfinish=matte","native_demo:amber_tile","native_demo:make_amber_tile"]);
        let r=inspect(b"NMOD1\tempty\t65535.65535.65535");assert_eq!([u16(&r,4),u16(&r,10),u16(&r,12),u16(&r,14)],[0,0,0,0]);
        assert_eq!(texts(&r),["empty","65535.65535.65535","","",""]);
        let mut lines=std::str::from_utf8(DEMO).unwrap().lines();let h=lines.next().unwrap();let mut rest:Vec<_>=lines.collect();rest.reverse();
        let reordered=format!("{h}\n{}\n",rest.join("\n"));let a=inspect(DEMO);let b=inspect(reordered.as_bytes());assert_eq!(a.bytes[..a.len],b.bytes[..b.len]);
    }
    #[test]fn exact_limits_fail_closed_and_ffi(){
        fail(&[],1);fail(&vec![0;65537],1);fail(&[0xff],2);fail(b"NMOD2\ta\t1.0.0",4);
        fail(b"NMOD1\tminecraft\t1.0.0",6);fail(b"NMOD1\ta\t01.0.0",7);
        fail(b"NMOD1\ta\t1.0.0\r\n",8);
        fail(b"NMOD1\ta\t1.0.0\nscript\ta:x\tfoo",10);
        fail(b"NMOD1\ta\t1.0.0\nblock\ta:x\tjava",11);
        fail(b"NMOD1\ta\t1.0.0\ndepends\tb\t1.0.0",14);
        fail(b"NMOD1\ta\t1.0.0\ndepends\ta\t1.0.0",16);
        fail(b"NMOD1\ta\t1.0.0\nblock\ta:x\tstorage_only",20);
        fail(b"NMOD1\ta\t1.0.0\nitem\ta:x\t64\tplain\nitem\ta:x\t64\tplain",21);
        fail(b"NMOD1\ta\t1.0.0\nitem\ta:x\t0\tplain",26);
        // Single input is never interpreted as an archive or package list.
        fail(b"NMOD1\ta\t1.0.0\nNMOD1\tb\t2.0.0",10);
        let mut out=[0xaa;MAX_REPORT];
        assert_eq!(unsafe{voxel_inspect_native_mod(DEMO.as_ptr(),DEMO.len(),out.as_mut_ptr(),MAX_REPORT-1)},0);
        assert!(out.iter().all(|&b|b==0xaa));
        assert_eq!(unsafe{voxel_inspect_native_mod(std::ptr::null(),65537,out.as_mut_ptr(),MAX_REPORT)},MIN_REPORT);
        assert_eq!(out[4],1);
        assert_eq!(unsafe{voxel_inspect_native_mod(std::ptr::null(),1,out.as_mut_ptr(),MAX_REPORT)},MIN_REPORT);
        assert_eq!(out[4],30);
        assert_eq!(unsafe{voxel_inspect_native_mod(DEMO.as_ptr(),DEMO.len(),out.as_mut_ptr(),MAX_REPORT)},inspect(DEMO).len);
    }
}
