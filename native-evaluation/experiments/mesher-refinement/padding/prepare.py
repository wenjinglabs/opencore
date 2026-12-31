#!/usr/bin/env python3
"""Generate an offline paired probe from fixed, hash-verified UTF-8 sources.
--fetch permits only these six text files at the pinned historical commit.
"""
import argparse, hashlib, pathlib, shutil, subprocess, urllib.request
P=pathlib.Path
PIN='97dd36553a67cbd7af3038603464f7725b9efaa0'
FILES={
'LICENSE':('LICENSE','e959a076e9fa4b8c1fcf990b2253a935da5bb5f4'),
'THIRD_PARTY_NOTICES.md':('THIRD_PARTY_NOTICES.md','41447943ece1582ebb10722ef9e9c85cb4f6fe7d'),
'mesher.rs':('crates/horizon-client-render/src/mesher.rs','9c87aecdaed8b44b4f7e5f913294019a64f7a120'),
'chunk.rs':('crates/horizon-client-render/src/chunk.rs','ff1884628868f75e26c1be79189c70f89411b6e9'),
'paletted.rs':('crates/horizon-core/src/paletted.rs','8a6957ead1cc8411bbed8ace7f1a21d2c57de65d'),
'storage.rs':('crates/horizon-core/src/storage.rs','62e0ef8e01bd15b4b10919333766a0b828437d74')}
def blob(b):
    return hashlib.sha1(b'blob '+str(len(b)).encode()+b'\0'+b).hexdigest()
def exact_fn(text, signature):
    begin=text.index(signature)
    end=begin+text[begin:].index('{'); depth=1
    while depth:
        end+=1
        depth+=int(text[end]=='{')-int(text[end]=='}')
    return '#[inline]\n'+text[begin:end+1]+'\n'
def span(s, a, b, start=0):
    i=s.index(a,start); return s[i:s.index(b,i)]
if __name__=='__main__':
    ap=argparse.ArgumentParser(__doc__); ap.add_argument('--source-dir',default='inputs'); ap.add_argument('--out-dir',default='build'); ap.add_argument('--fetch',action='store_true')
    args=ap.parse_args(); inp=P(args.source_dir); out=P(args.out_dir); out.mkdir(parents=True,exist_ok=True); src={}
    for short,(path,sha) in FILES.items():
        f=inp/short
        if not f.is_file() and args.fetch:
            with urllib.request.urlopen(f'https://raw.githubusercontent.com/starling-client/starling/{PIN}/{path}',timeout=30) as r: raw=r.read(300001)
            if len(raw)>300000 or blob(raw)!=sha: raise ValueError('unexpected source '+short)
            inp.mkdir(parents=True,exist_ok=True); f.write_bytes(raw)
        raw=f.read_bytes()
        if blob(raw)!=sha: raise ValueError('wrong Git blob for '+short)
        src[short]=raw.decode('utf-8')
    for short in ('LICENSE','THIRD_PARTY_NOTICES.md','storage.rs','paletted.rs'): shutil.copyfile(inp/short,out/short)
    applied=out/'candidate.rs'; applied.write_text(src['mesher.rs'])
    subprocess.run(['patch','--forward','--batch','--fuzz=0',str(applied),str(P(__file__).resolve().with_name('previous.patch'))],check=True)
    if blob(applied.read_bytes())!='caeadad09079723b769e2595a7cfe124b92679ec': raise ValueError('candidate hash mismatch')
    third=out/'cold.rs.full'; third.write_text(src['mesher.rs'])
    subprocess.run(['patch','--forward','--batch','--fuzz=0',str(third),str(P(__file__).resolve().with_name('cold-edge.patch'))],check=True)
    if blob(third.read_bytes())!='3996afe7fc5eba8b701f1261f183a132c891b0e8': raise ValueError('third hash mismatch')
    for name,s in [('before',src['mesher.rs']),('after',applied.read_text()),('cold',third.read_text())]:
        body=span(s,'const B: i32','/// `pi\x60\'s index offset')+span(s,'#[derive(Default)]\nstruct Padded','// Direction order is the same')
        # Padded methods/fields remain unchanged; expose data via a harness-only wrapper.
        (out/(name+'.rs')).write_text('use crate::chunk::{Chunk,MIN_Y};\n'+body+"""
#[derive(Default)] pub struct Harness(Padded);
impl Harness {
    #[inline(never)] pub fn fill(&mut self, reg: &[[Option<&Chunk>;3];3], sy:i32, own:&mut [u32;4096]){
        self.0.fill(reg,sy,own);
    }
    pub fn data(&self)->(&[u32],&[u8]) { (&self.0.blocks,&self.0.light) }
}
""")
    s=src['chunk.rs']; section=s[s.index('impl Section {'):]; chunk=s[s.index('impl Chunk {'):]
    b='use crate::paletted::PalettedContainer;\nuse std::sync::Arc;\n'
    b+=span(s,'pub const MIN_Y:', '\n')+'\n'+span(s,'pub enum Light {','impl Light {')
    b+='impl Light {\n'+exact_fn(s[s.index('impl Light {'):],'pub fn get(&self, i: usize) -> u8')+exact_fn(s,'pub fn copy_run(&self, at: usize, out: &mut [u8])')+'}\n'
    b+=exact_fn(s,'pub fn index(x: i32, y: i32, z: i32)')
    b+='pub struct Section { pub blocks: PalettedContainer, pub light: Light }\nimpl Section {\n'
    for sig in ['pub fn get(&self, i: usize) -> u32','pub fn unpack(&self','pub fn light(&self, i: usize)']: b+=exact_fn(section,sig)
    b+='}\npub struct Chunk { pub min_y:i32, pub sections:Vec<Arc<Section>> }\nimpl Chunk {\n'
    for sig in ['pub fn min_y(&self)','pub fn section_index(&self','pub fn get(&self, x:','pub fn light(&self, x:','pub fn section_at(&self']: b+=exact_fn(chunk,sig)
    (out/'chunk.rs').write_text(b+'}\n')
    shutil.copyfile(P(__file__).resolve().with_name('probe.rs'),out/'probe.rs')
    print('Verified 6 upstream blobs, candidate, and generated paired Padded::fill probes.')
