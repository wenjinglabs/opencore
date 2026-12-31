#!/usr/bin/env python3
"""Check restored actual test class/helper bytes against archived .24 pins."""
from pathlib import Path
import hashlib,sys
if len(sys.argv)!=2:raise SystemExit('usage: verify-old-host.py HOST_PROOF/old100')
h=Path(__file__).resolve().parents[1];host=Path(sys.argv[1]).resolve()
helper={'host/scene3-host.map','host/libhostegl.so','host/libeditableegl.so','host/include/jni.h'}
ncls=nh=0
for line in (h/'results/old-stage-artifacts.sha256').read_text().splitlines():
 d,n=line.split(maxsplit=1)
 if not (n.startswith('host/classes/') or n in helper):continue
 p=host/n.removeprefix('host/')
 assert p.is_file() and hashlib.sha256(p.read_bytes()).hexdigest()==d,n
 if n in helper:nh+=1
 else:ncls+=1
assert (ncls,nh)==(29,4)
print('PASS 29 original exact .24 host classes + 4 JNI/header/map/helper bytes; host full DSO scratch path differs')
