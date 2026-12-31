#!/usr/bin/env python3
"""Pin original/slice baseline study, C changes only exact builtin table access."""
from pathlib import Path
import sys,hashlib,shutil,subprocess
h=Path(__file__).resolve().parent;prior=h.parent/'resident-state-layout'
out=Path(sys.argv[1]).resolve();mode=sys.argv[2];arm=sys.argv[3]
assert mode in ('core','readonly','editable','finite')and arm in('A','B','C')
if out.exists():raise SystemExit('refuse preexisting output')
def check(p,d):
 if hashlib.sha256(p.read_bytes()).hexdigest()!=d:raise SystemExit('source pin mismatch '+str(p))
check(prior/'results/SHA256SUMS','b8b300263b82ffa0a341849620968a0a0edfc5f17b5425cce49d0b2b8a295aa2')
for row in (prior/'results/SHA256SUMS').read_text().splitlines():
 d,f=row.split(maxsplit=1);check(prior/f,d)
subprocess.run([sys.executable,str(prior/'prepare.py'),str(out),mode,('B'if arm=='C'else arm)],check=True)
# Same packed leaves copied to A/B/C for a prepared source-closure diff;
# only C references them. A/B normal binaries from parent study may also be
# reused exact because these additional unused static source files do not
# enter their compilation.
for f,d in {'packed-text.txt': '9691bdd3f69a45f5e9a69a5c36bf7ddd1ef15a789f57bd181d79156a2b2f7734', 'packed-offsets.rs': '2463554ed63bec1965dd9ae7b7244b599a72a24de1c101c490539c9f591298aa'}.items():
 check(h/f,d);shutil.copyfile(h/f,out/'state-registry-v2'/f)
if arm=='C':
 p=out/'state-registry-v2/registry.rs';check(p,'f8616088c7a4fd11dc52394f4b5d5a569edcaa7e6196cf65294abda507642ed3')
 s=p.read_text()
 def once(a,b):
  global s
  if s.count(a)!=1:raise SystemExit('pinned source context mismatch '+a)
  s=s.replace(a,b)
 once('include!("builtin-table.rs");','include!("packed-offsets.rs");')
 once('for (i,line)in BUILTIN_CANONICAL.iter().enumerate(){fingerprint_entry(&mut hash,i as u16,line);}',
      'for raw in 0..BUILTIN_COUNT{let line=builtin_canonical(raw).expect("source-pinned builtin");fingerprint_entry(&mut hash,raw,line);}')
 once('BUILTIN_CANONICAL.get(x as usize).copied()','builtin_canonical(x)')
 p.write_text(s)
