#!/usr/bin/env python3
"""Bounded synthetic negative checks on exact old source, no native execution."""
from pathlib import Path
import shutil,subprocess,sys,tempfile
if len(sys.argv)!=3:raise SystemExit('usage: closure-negative.py EXACT_024_CORE_SOURCE EXTERNAL_SCRATCH')
h=Path(__file__).resolve().parents[1];src=Path(sys.argv[1]).resolve();root=Path(sys.argv[2]).resolve()
assert not root.is_relative_to(h.parents[2])
root.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory(prefix='negative-',dir=root) as work:
 w=Path(work);bad=w/'bad';shutil.copytree(src,bad)
 extra=bad/'native-evaluation/extra.txt';extra.write_text('not a native source')
 a=subprocess.run([sys.executable,'-B',str(h/'prepare.py'),str(bad),str(w/'out1'),'common'],capture_output=True,text=True)
 assert a.returncode!=0 and 'file set mismatch' in a.stderr
 extra.unlink()
 f=bad/'native-evaluation/voxel-opt/native/build.sh';f.write_text(f.read_text()+'\n# synthetic drift\n')
 b=subprocess.run([sys.executable,'-B',str(h/'prepare.py'),str(bad),str(w/'out2'),'common'],capture_output=True,text=True)
 assert b.returncode!=0 and 'source pin mismatch' in b.stderr
 print('PASS two hostile old source closure cases refused')
