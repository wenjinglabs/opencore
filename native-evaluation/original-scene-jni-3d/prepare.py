#!/usr/bin/env python3
"""Generate exact approved original scene module closure into scratch."""
import hashlib, subprocess,sys,shutil
from pathlib import Path
h=Path(__file__).resolve().parent; service=h.parent/'original-scene-service-3d'
pins={
 'prepare.py':'b0f2b58bd33875b8ea172e24dc306f02862f8131d748d237e2a8aa30c44da814',
 'original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',
 'presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d',
 'service.rs':'51a5868aaa6fd2969c00f99c26bd19c19dd5341bec926dba93ba19c8a22e832e',
}
for f,d in pins.items():assert hashlib.sha256((service/f).read_bytes()).hexdigest()==d,f
copy=h.parent/'original-scene-front-blit'
copy_pins={
 'prepare.py':'9e6f65f599493657b542a404b347a0080fa456ae3615dc757ac8d19264343698',
 'transfer.rs':'0eb71f34a04314b1cf1d46bd93ed0316fda007661889677e1226ff6fb90b13f2',
 'service-transfer.rs':'ca8c5db97cbd4ee383b89d5b534acde7729d19f8f3b88d46842411dbdfdd85f3',
}
for f,d in copy_pins.items():assert hashlib.sha256((copy/f).read_bytes()).hexdigest()==d,f
out=Path(sys.argv[1]).resolve()
subprocess.run([sys.executable,str(copy/'prepare.py'),str(out)],check=True)
for f in ('lib.rs','bridge.rs','host_oracle.rs'):
 shutil.copyfile(h/'native'/f,out/f)
