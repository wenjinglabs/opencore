#!/usr/bin/env python3
"""Build the entire pinned arena module (excluding its own cfg(test) tests) using a mock WGPU."""
from pathlib import Path
import argparse, hashlib, os, shutil, subprocess, tempfile
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('source',type=Path,help='Path to upstream arena.rs at SHA-checked MIT pin')
p.add_argument('--license',type=Path,required=True,help='Pinned repository LICENSE')
p.add_argument('--notices',type=Path,required=True,help='Pinned repository THIRD_PARTY_NOTICES.md')
p.add_argument('--output',type=Path,required=True,help='Empty or new directory to store probe stdout')
p.add_argument('--rustc',default='rustc')
p.add_argument('--android-object',action='store_true',help='Also compile the mock probe to an Android AArch64 relocatable object (requires rust-std)')
args=p.parse_args()
pin='347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47'
cand='a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0'
def checked(f,sha):
    b=f.read_bytes()
    if hashlib.sha256(b).hexdigest()!=sha:raise SystemExit(f'Unexpected SHA256: {f}')
    return b
here=Path(__file__).resolve().parent
checked(args.license,'b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df')
checked(args.notices,'7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a')
up=checked(args.source,pin)
patch=checked(here/'growth.patch','e345d23e3eb89a4c393082b63f86feac3c268189888f4bb21f2bf18eca0edd70')
rustc=shutil.which(args.rustc)
if not rustc:raise SystemExit('rustc not found')
rustc=str(Path(rustc).resolve()) if Path(rustc).is_absolute()==False else rustc
args.output.mkdir(parents=True,exist_ok=True)
if any(args.output.iterdir()):raise SystemExit('Output directory must be empty')
with tempfile.TemporaryDirectory() as temp:
    wd=Path(temp); s=wd/'arena.rs';s.write_bytes(up)
    subprocess.run(['patch','--batch','--fuzz=0',str(s)],input=patch,check=True)
    candidate=checked(s,cand)
    shutil.copyfile(here/'mock.rs',wd/'mock.rs')
    for label,src in [('baseline',up),('candidate',candidate)]:
        (wd/'arena_with_tests.rs').write_bytes(src+b'\n'+(here/'probe.rs').read_bytes())
        env=os.environ.copy();env['IS_CANDIDATE']='yes' if label=='candidate' else 'no'
        cmd=[rustc,'--edition=2024','-C','opt-level=2',str(wd/'mock.rs')]
        subprocess.run(cmd+['-o',str(wd/'probe')],check=True,env=env)
        result=subprocess.run([str(wd/'probe')],stdout=subprocess.PIPE,check=True).stdout
        (args.output/(label+'.csv')).write_bytes(result)
        if args.android_object:
            subprocess.run(cmd+['--target','aarch64-linux-android','--emit=obj','-o',str(wd/'probe.o')],check=True,env=env)
            b=(wd/'probe.o').read_bytes()
            assert b[:6]==b'\x7fELF\x02\x01' and int.from_bytes(b[16:18],'little')==1 and int.from_bytes(b[18:20],'little')==183
            print(label,'AArch64 Android relocatable mock object passed')
