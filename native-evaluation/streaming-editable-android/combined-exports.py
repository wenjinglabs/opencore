#!/usr/bin/env python3
"""Exact pinned old exports plus only new EditableStreamingActivity names."""
from pathlib import Path
import hashlib,re,sys
h=Path(__file__).resolve().parent
old=(h/'../voxel-opt/native/exports.map').read_text()
names=re.findall(r'\bJNI\((nativeEditable\w+)\)',(h/'native/jni.c').read_text())
assert len(names)==15 and len(set(names))==15
assert old.count('\n local: *;')==1
all_names=re.findall(r'^\s*(Java_\w+);',old,re.M)
prefix="Java_io_opencore_voxelpreview_EditableStreamingActivity_"
base=[name for name in all_names if not name.startswith(prefix)]
assert len(base)==37 and len(set(base))==37
assert hashlib.sha256(('\n'.join(base)+'\n').encode()).hexdigest()=="22eb299ac0ca064a0a88138b19d1a0357ecb8a4a534617e1ebf6b5c033e0a033"
extras=[name for name in all_names if name.startswith(prefix)]
expected=[prefix+name for name in names]
if extras:
 assert extras==expected and len(all_names)==52
 result=old
else:
 assert len(all_names)==37
 result=old.replace('\n local: *;', '\n'+''.join('  '+name+';\n' for name in expected)+' local: *;')
Path(sys.argv[1]).write_text(result)
