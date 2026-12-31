#!/usr/bin/env python3
"""Build exact source-pinned actual scene A, borrowed-checked B, fused C in fresh scratch."""
from pathlib import Path
import hashlib,subprocess,sys,shutil,json
here=Path(__file__).resolve().parent;root=here.parent;base=root/'original-scene-service-3d'
pins={root/'cold-section-codec/codec.rs':'7a23d91a2fb47a538515e7e9edeed8ed3c8403769f870ee8042d4efcb786030a',root/'cold-section-codec/crc.rs':'a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9',root/'section-payload-owner-3d/extension.rs':'0ef68baf2ebb0acb032ebbd296e180f5f3d492162fc834c3ec2ee6754b9c8d7d',base/'original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',base/'prepare.py':'b0f2b58bd33875b8ea172e24dc306f02862f8131d748d237e2a8aa30c44da814'}
for f,want in pins.items():assert hashlib.sha256(f.read_bytes()).hexdigest()==want,str(f)
out=Path(sys.argv[1]).resolve();v=sys.argv[2];assert v in ('A','B','C')
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
codec=root/'cold-section-codec/codec.rs'
# Keep a second exact untouched baseline codec module for independent oracle
# (CRC and registry path pins checked by base generator).
source=codec.read_text().replace('../state-registry-v2/registry.rs',str(root/'state-registry-v2/registry.rs')).replace('#[path="crc.rs"]',f'#[path={json.dumps(str(root/"cold-section-codec/crc.rs"))}]')
(out/'baseline_codec.rs').write_text(source)
def rep(s,a,b):
 assert s.count(a)==1,a[:80]
 return s.replace(a,b)
if v!='A':
 # Shared decode logic lives in immutable checked borrowed view, no raw constructor.
 source=rep(source,'pub struct ColdSection{bytes:Box<[u8]>,dominant:Option<u8>}','pub struct ColdSection{bytes:Box<[u8]>,dominant:Option<u8>}\n/// Immutable checked borrow; parser still executes every wire validation.\npub(crate) struct CheckedSection<\'a>{bytes:&\'a [u8],dominant:Option<u8>}')
 source=rep(source,'    pub fn parse(reg:&Registry,b:&[u8])->R<Self>{\n','''    pub fn parse(reg:&Registry,b:&[u8])->R<Self>{
        let checked=CheckedSection::parse(reg,b)?;
        Ok(Self{bytes:checked.bytes.into(),dominant:checked.dominant})
    }
    pub fn bytes(&self)->&[u8]{&self.bytes}
    pub fn backing_bytes(&self)->usize{self.bytes.len()}
    pub fn width(&self)->u8{self.bytes[6]}
    pub fn palette_count(&self)->usize{code(&self.bytes[52..54])as usize}
    pub fn origin(&self)->[i32;3]{std::array::from_fn(|i|i32::from_le_bytes(self.bytes[40+i*4..44+i*4].try_into().unwrap()))}
    pub fn fingerprint(&self)->[u8;32]{self.bytes[8..40].try_into().unwrap()}
    pub fn repeated_byte(&self)->Option<u8>{self.dominant}
    pub fn decode_into(&self,reg:&Registry,out:&mut [u16;CELLS],path:DecodePath)->R<()>{
        CheckedSection{bytes:&self.bytes,dominant:self.dominant}.decode_into(reg,out,path)
    }
}
impl<'a> CheckedSection<'a>{
    pub(crate) fn parse(reg:&Registry,b:&'a [u8])->R<Self>{
''')
 source=rep(source,'Ok(Self{bytes:b.into(),dominant:dominant(w,data)})','Ok(Self{bytes:b,dominant:dominant(w,data)})')
 # C merges packed byte scan and validation; encode specializes lanes (same sorted palette).
 if v=='C':
  old=source[source.index('fn dominant(w:'):source.index('/// Immutable exact-length')]
  source=rep(source,old,(here/'histogram.inc.rs').read_text())
  src='''        }else{
            let mut prev=None;'''
  source=rep(source,src,'''        }else{
            let mut prev=None;''') # unchanged palette header validation
  old='''            if w!=0{
                let mut used=[0u64;4];let mask=(1u16<<w)-1;
                for &byte in data{for lane in 0..8/w{
                    let i=((u16::from(byte)>>(lane*w))&mask)as usize;
                    if i>=n{return Err(Error::Index)}used[i/64]|=1u64<<(i%64);
                }}
                if used.iter().map(|v|v.count_ones()as usize).sum::<usize>()!=n{return Err(Error::NonCanonical)}
            }
        }
        Ok(Self{bytes:b,dominant:dominant(w,data)})'''
  source=rep(source,old,'''            if w!=0{
                let counts=histogram(data);
                validate_used(w,n,&counts)?;
                return Ok(Self{bytes:b,dominant:dominant_counts(w,data,&counts)})
            }
        }
        Ok(Self{bytes:b,dominant:None})''')
  old='''                let lanes=8/w as usize;
                for chunk in cells.chunks_exact(lanes){
                    let mut byte=0;for (i,&raw) in chunk.iter().enumerate(){byte|=local[raw as usize]<<(i*w as usize)}
                    b.push(byte);
                }'''
  source=rep(source,old,(here/'lanes.inc.rs').read_text())
 (out/'candidate_codec.rs').write_text(source)
 p=out/'owner.rs';s=p.read_text()
 s=rep(s,f'#[path={json.dumps(str(codec))}]pub mod codec;',f'#[path={json.dumps(str(out/"candidate_codec.rs"))}]pub mod codec;')
 s=rep(s,'    let cold=ColdSection::parse(reg,bytes)?;','    let cold=codec::CheckedSection::parse(reg,bytes)?;')
 # Preserve conservative admission reservation to keep exact semantics.
 p.write_text(s)
for f in here.glob('*.rs'):
 if not f.name.endswith('.inc.rs'):shutil.copyfile(f,out/f.name)
if len(sys.argv)==4:
 assert sys.argv[3]=='--wire-oracle'
 p=out/'budget.rs';s=p.read_text()
 for old,new in [
 ('let x=ColdSection::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells)?;', 'let x=ColdSection::encode(registry,self.fingerprint,owned_origin(self.tag.key),cells)?;\n        wire_capture(self.tag.key,x.bytes());'),
 ('let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;', 'let input=ColdSection::encode(registry,registry.fingerprint(),owned_origin(key),&cells)?;\n            wire_capture(key,input.bytes());')]:
  s=rep(s,old,new)
 s+="""
 std::thread_local!{static WIRE:std::cell::RefCell<Vec<(Key,Vec<u8>)>>=const{std::cell::RefCell::new(Vec::new())};}
 fn wire_capture(k:Key,b:&[u8]){WIRE.with(|v|v.borrow_mut().push((k,b.to_vec())));}
 pub fn take_wire_capture()->Vec<(Key,Vec<u8>)>{WIRE.with(|v|std::mem::take(&mut *v.borrow_mut()))}
 """
 p.write_text(s)
