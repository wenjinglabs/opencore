#!/usr/bin/env python3
"""Stage exact sources and minimal shared gate patch; never edit production."""
from pathlib import Path
import sys, hashlib, shutil, subprocess
here=Path(__file__).resolve().parent
root=here.parent
out=Path(sys.argv[1]).resolve()
out.mkdir(parents=True,exist_ok=True)
assert not any(out.iterdir()),"fresh empty target only"
prod=root/'voxel-opt/android/src/io/opencore/voxelpreview'
owner=root/'original-scene-android-egl-loop'
glue=root/'original-scene-owner-route-glue'
base=root/'original-scene-present-ui-3d'
pins={
    prod/'StreamingPreviewLaunch.java':'0b206b63fdabb55b559bf46ee751a47054bfdb091bd87467cf16c2881e9969ec',
    owner/'EglOwnerLoop.java':'ac26d42b3a5f62dafb145ff13cf123a49f47c03587e033507a87c2f2ba4f818b',
    owner/'AndroidEgl14Backend.java':'cbb9cea7e0fd3b91d847d842bcfc5c5640008382a44f6e87f45643d674fc0a79',
    owner/'AndroidDisplayRef.java':'2df7f92480d53beb4ddcfd3683246543f7a2f7b5bafeb4982c26b77a19ea46b4',
    owner/'SurfaceHolderEglBridge.java':'347eeb8e5f1c268e1a917b40978300b6552cd7ab31014c9f2b83e8c3e1d99102',
    glue/'Scene3DOwnerRoutePort.java':'01d6a2e25d4605ca4ab04a55c0c6c947d9fc1e3493aa6f8d33473af1d22173aa',
    glue/'Scene3DOwnerRouteHostTest.java':'aa83feff71607bdc7cd1c4f6bf3d2af3634be85b18aaafdafcbdfc43efed163a',
    base/'Scene3DPresentInfo.java':'571969b18582d45e480612f9fdcf9cc20b6fcfeeda877636b6559caf1b9483ec',
    base/'Scene3DPresentJniAdapter.java':'40fcf2515c854828ddbf30a758c44872e800bffc3182b25764143dfe6c6e647a',
    base/'route.patch':'3db9343eadd64e58ecadae2557c1c02e275d46b1362cd60d68d95523ce2b42a1',
    base/'prepare.py':'b164cfdef341c08b32dfde80a177d928e6457bd12ebf1049a0c22b18756141b8',
}
gate=prod/'StreamingEntryGate.java'
gate_before='6ab27f197d0fd509aa708c4d89abfce05208fd3ac0553963e44d6888da4a17b4'
gate_after='1cebc3f56c22f6b104ffca6f10a24c02fcc7f4b889c54d181aeb6901b07c8a12'
gate_hash=hashlib.sha256(gate.read_bytes()).hexdigest()
assert gate_hash in (gate_before,gate_after),'gate exact prior/installed pin mismatch'
for p,h in pins.items():assert hashlib.sha256(p.read_bytes()).hexdigest()==h,"pin mismatch "+str(p)
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
for p in pins:
    if p.suffix=='.java' and p.parent in (prod,owner,glue):shutil.copyfile(p,out/p.name)
shutil.copyfile(gate,out/gate.name)
if gate_hash==gate_before:subprocess.run(['patch','--batch','--forward','--fuzz=0','-p0','-i',str(here/'streaming-gate.patch')],cwd=out,check=True)
assert hashlib.sha256((out/gate.name).read_bytes()).hexdigest()==gate_after,'exact gate extension mismatch'
for p in here.glob('*.java'):shutil.copyfile(p,out/p.name)
