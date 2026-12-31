#!/usr/bin/env python3
"""Pin frozen Info112 route and generate additive presentation route in fresh scratch."""
from pathlib import Path
import hashlib, shutil, subprocess,sys
here=Path(__file__).resolve().parent
base=here.parent/'original-scene-ui-3d'
out=Path(sys.argv[1]).resolve()
out.mkdir(parents=True,exist_ok=True)
assert not any(out.iterdir()),"fresh empty target only"
pins={
 'Scene3DInfo.java':'0d087786f49b4b4deccf42c77bad45fd0ca3e0164c04e8ce2ce5f6f64fa78eb1',
 'Scene3DRoute.java':'7ada83850e4e775c4cca830fa10b85159fb3e73dde3cbc05e4958eafc78ab3ed',
 'Scene3DRouteHostTest.java':'0dbb5ba46058ce578063c62aece5ea9b3e85b49dc4b7033d82f290975860eb97',
}
for name,expected in pins.items():
 assert hashlib.sha256((base/name).read_bytes()).hexdigest()==expected,"base source pin mismatch: "+name
 if name!='Scene3DRouteHostTest.java':shutil.copyfile(base/name,out/name)
subprocess.run(['patch','--batch','--forward','--fuzz=0','-p0','-i',str(here/'route.patch')],cwd=out,check=True)
for name in ['Scene3DPresentInfo.java','Scene3DPresentJniAdapter.java','Scene3DPresentRouteHostTest.java']:
 shutil.copyfile(here/name,out/name)
