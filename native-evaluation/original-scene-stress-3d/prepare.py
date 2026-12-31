#!/usr/bin/env python3
"""Generate only an isolated stress harness over exact frozen service."""
import argparse,hashlib,subprocess,sys,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;S=R.parent/'original-scene-service-3d'
PINS={
'prepare.py':'b0f2b58bd33875b8ea172e24dc306f02862f8131d748d237e2a8aa30c44da814',
'original.rs':'c36ca8cebf8d2197cd57a5f37976d36837268647c9c564a0d4942e6bab43006f',
'presenter.rs':'3e11c5758d148a215fcce0592f90758b1da3f0fc7b4ed0ea1bbf2281c5dfee1d',
'service.rs':'51a5868aaa6fd2969c00f99c26bd19c19dd5341bec926dba93ba19c8a22e832e',
'check.rs':'e49b31ab0d5f2ae48b98866e21ed13e6bb73ad118d0bc10c722ff4539da7bbb6',
'probe.rs':'d65bcecf05103b3ced42b34d2e046af7dba4c08cbe4bc9ff980c5bf9cfa6504d',
}
p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
for f,h in PINS.items():
 if hashlib.sha256((S/f).read_bytes()).hexdigest()!=h:raise SystemExit('source pin mismatch')
subprocess.run([sys.executable,str(S/'prepare.py'),str(out)],check=True)
shutil.copyfile(R/'stress.rs',out/'stress.rs')
