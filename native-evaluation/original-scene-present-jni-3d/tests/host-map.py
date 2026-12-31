#!/usr/bin/env python3
"""Exact release map + test-only Java host helper symbols."""
from pathlib import Path
import sys,re
h=Path(__file__).resolve().parent;old=h.parent.parent/'original-scene-jni-3d'
s=Path(sys.argv[1]).read_text();assert len(re.findall(r'^\s*Java_\w+;',s,re.M))==74 and s.count(' local: *;')==1
names=[]
for path,prefix,pat in [
 (old/'native/jni.c','Scene3DHostEgl','TEST'),
 (old/'tests/host-egl.c','Scene3DHostEgl','J'),
 (h.parent/'native/default_jni.c','Scene3DPresentHostEgl','PRESENT_TEST'),
 (h/'present-egl.c','Scene3DPresentHostEgl','J')]:
 for name in re.findall(r'JNIEXPORT\s+\w+\s+JNICALL\s+'+pat+r'\((\w+)\)',path.read_text()):
  names.append('Java_io_opencore_voxelpreview_'+prefix+'_'+name)
assert len(set(names))==len(names)==15,names
Path(sys.argv[2]).write_text(s.replace(' local: *;',''.join('  '+n+';\n'for n in names)+' local: *;'))
