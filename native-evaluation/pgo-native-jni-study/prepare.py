#!/usr/bin/env python3
"""Exact selected .25/.26 native 331 source, one stable scratch tree for A/P/B."""
from pathlib import Path
import hashlib,importlib.util,shutil,subprocess,sys
H=Path(__file__).resolve().parent;helper=H.parent/'scene3-transient-upload-study/prepare.py'
assert hashlib.sha256(helper.read_bytes()).hexdigest()=='af0408ab46651c8ecdab9cb81cb7dc81ce8b8206b5166628ef096f4c2f279557'
spec=importlib.util.spec_from_file_location('exact_pgo_source',helper);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
assert len(sys.argv)==3,'usage: prepare.py EXACT_FINAL_CORE_EXTRACT/source OUT'
src,out=map(lambda p:Path(p).resolve(),sys.argv[1:]);assert not out.exists() and not out.is_relative_to(H.parents[1])and not out.is_relative_to(src);m.closure(src);out.mkdir(mode=0o700,parents=True)
root=out/'source';shutil.copytree(src/'native-evaluation',root/'native-evaluation',copy_function=shutil.copy2);ne=m.closure(root)
# Exact released sources; generated SWD1 children must be byte-identical,
# no change to any of the original closed source leaves.
subprocess.run([sys.executable,'-B',str(ne/'streaming-editable-android/native/generate.py')],check=True);m.closure(root)
gen=out/'generated';gen.mkdir()
for sub,name in [('original-scene-present-jni-3d','readonly'),('multi-y-editable-jni','d224'),('multi-y-finite-jni','f256')]:
 route=gen/name;route.mkdir();subprocess.run([sys.executable,'-B',str(ne/sub/'prepare.py'),str(route/'generated')],check=True)
# Pin actual runtime source closure including generated absolute reference
# paths in this one experiment tree. A/P/B share the very same source files.
files=sorted((p for d in (root,gen)for p in d.rglob('*')if p.is_file()),key=lambda p:str(p.relative_to(out)))
(out/'generated.sha256').write_text(''.join(f'{m.sha(p)}  {p.relative_to(out)}\n'for p in files));m.closure(root)
print('PASS exact selected native331 source bytes and modes, generated',len(files),'total leaves, one stable input tree for A/P/B')
