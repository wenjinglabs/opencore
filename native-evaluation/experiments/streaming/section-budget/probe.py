#!/usr/bin/env python3
"""Run the exact isolated pinned mesh admission loop with actual masks/dirty-column methods."""
import argparse, hashlib, os, shutil, subprocess, tempfile
from pathlib import Path
a=argparse.ArgumentParser(description=__doc__)
a.add_argument('source_dir', type=Path, help='Pinned streaming.rs, bounded.rs, section_mask.rs, world.rs, LICENSE, THIRD_PARTY_NOTICES.md')
a.add_argument('--rustc',default='rustc')
a.add_argument('--android-object',action='store_true')
v=a.parse_args()
base='313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48'
cand='29194a9bfb1d8e6cdea62f580bf149a1d7d1b8cd6065d10d308bf5e0e72e9e42'
soft='61bc73a0067a54b4584a76a9d60e0b5bffe9322862229d35998d68b665195170'
here=Path(__file__).resolve().parent
def read(p,h):
    raw=p.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=h: raise SystemExit('wrong input: '+str(p))
    return raw.decode()
pins={'streaming.rs':base,'bounded.rs':'779673438578d5f4e21a0e69fa67054dee8af33cf9b2af22986d9cb487663d71','section_mask.rs':'032ac5644e93255089b0a8ad5a78b2d4340b9b78d54a2807a21c5c0a498f9c4c','world.rs':'9e1e9f52ba81f71c77605252ea711ca567c06516c26e36361a8d6a968f3da360','LICENSE':'b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df','THIRD_PARTY_NOTICES.md':'7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a'}
src={n:read(v.source_dir/n,h) for n,h in pins.items()}
patch=read(here/'section_budget.patch','fa4ae31f4b3d7047e192d7cab4b4ebb1344a411681aa0ae58233b62e9410ab8d')
with tempfile.TemporaryDirectory() as d:
    d=Path(d); f=d/'candidate.rs';f.write_text(src['streaming.rs'])
    subprocess.run(['patch','-s','--batch','--forward','--fuzz=0',str(f)],input=patch,text=True,check=True)
    soft_file=d/'soft.rs';soft_file.write_text(src['streaming.rs'])
    soft_patch=read(here/'column_budget.patch','88db4b87525ce3e4bc2a2d4a8df1affc66a66c33dd904ab921139b7d2ef3841a')
    subprocess.run(['patch','-s','--batch','--forward','--fuzz=0',str(soft_file)],input=soft_patch,text=True,check=True)
    dirty=src['world.rs'].split('#[derive(Clone, Debug, Default)]\npub struct DirtySections',1)[1].split('pub struct World {',1)[0]
    (d/'dirty.rs').write_text('#[derive(Clone, Debug, Default)]\npub struct DirtySections'+dirty)
    for n in ['bounded.rs','section_mask.rs']: (d/n).write_text(src[n])
    for variant,stream in [('old',src['streaming.rs']),('new',read(f,cand)),('soft',read(soft_file,soft))]:
        start=stream.index('        let room = (self.workers * 32)')
        end=stream.index('        self.cover_current = false;',start)
        # All source lines are unchanged. Only the surrounding world/worker is simulated.
        harness=(here/'probe.rs').read_text().replace('/* EXACT_ADMISSION */',stream[start:end])
        (d/'test.rs').write_text(harness)
        args=[v.rustc,'--edition=2024','-C','opt-level=2',str(d/'test.rs')]
        if variant=='new':args+=['--cfg','candidate']
        if variant=='soft':args+=['--cfg','soft']
        exe=d/'runner'; subprocess.run(args+['-o',str(exe)],check=True)
        print('variant='+variant,flush=True);subprocess.run([str(exe)],check=True)
        if v.android_object:
            obj=d/'test.o';subprocess.run(args+['--target','aarch64-linux-android','--emit=obj','-o',str(obj)],check=True)
            b=obj.read_bytes();assert b[:6]==b'\x7fELF\x02\x01' and int.from_bytes(b[18:20],'little')==183 and int.from_bytes(b[16:18],'little')==1
            print('AArch64 Android test harness object: OK',flush=True)
