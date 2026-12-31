#!/usr/bin/env python3
"""Verify an exact scheduler patch, then compile its new API and original queue census against a local queue."""
from pathlib import Path
import hashlib,argparse,subprocess,tempfile
ap=argparse.ArgumentParser(description=__doc__);ap.add_argument("inputs",type=Path,help="streaming.rs, queue_census.rs, LICENSE, THIRD_PARTY_NOTICES.md by basename");ap.add_argument("--rustc",default="rustc");ap.add_argument("--android-object",action="store_true");a=ap.parse_args()
h=Path(__file__).resolve().parent
def data(p,sha):
    b=p.read_bytes()
    if hashlib.sha256(b).hexdigest()!=sha:raise ValueError(f"Unexpected SHA256: {p}")
    return b
base=data(a.inputs/'streaming.rs','313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48')
legacy=data(a.inputs/'queue_census.rs','e749731ca3a17695fd16526beb9be26b1779f5549d8796d65335e161cc57a879')
data(a.inputs/'LICENSE','b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df')
data(a.inputs/'THIRD_PARTY_NOTICES.md','7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a')
patch=data(h/'census.patch','6d50e8ccb32f0527d345e530a47afee2e9daf28372dbce443d011da996336a3f')
with tempfile.TemporaryDirectory() as d:
    d=Path(d);p=d/'streaming.rs';p.write_bytes(base)
    subprocess.run(['patch','-s','--batch','--fuzz=0',str(p)],input=patch,check=True)
    s=data(p,'cf333b2551d7903ba0591ee43a221d4fb38633d43477d72014c89a178fa5dda6').decode()
    decl=s[s.index('struct Queued {'):s.index('struct Shared {')]
    api=s[s.index('/// Point-in-time counts from'):s.index('mod forced_cover;')]
    assert s.replace(api,'')==base.decode()
    (d/'queue_census.rs').write_bytes(legacy);(d/'probe.rs').write_text((h/'probe.rs').read_text().replace('/* QUEUED */',decl).replace('/* EXACT_DIAGNOSTIC */',api))
    cmd=[a.rustc,'--edition=2024','-Copt-level=2',str(d/'probe.rs')]
    subprocess.run(cmd+['-o',str(d/'probe')],check=True);subprocess.run([str(d/'probe')],check=True)
    if a.android_object:
        obj=d/'probe.o';subprocess.run(cmd+['--target','aarch64-linux-android','--emit=obj','-o',str(obj)],check=True)
        b=obj.read_bytes();assert b[:6]==b'\x7fELF\x02\x01' and int.from_bytes(b[16:18],'little')==1 and int.from_bytes(b[18:20],'little')==183
        print('AArch64 Android test harness object: OK')
