#!/usr/bin/env python3
"""Audit source modes against released Core ZIP and tracked new frozen leaves."""
from pathlib import Path
import hashlib,stat,subprocess,sys,zipfile
if len(sys.argv)!=3:raise SystemExit("usage: verify-mode-closure.py EXACT_024_CORE_ZIP STAGE")
h=Path(__file__).resolve().parents[1];repo=h.parents[2];z=Path(sys.argv[1]).resolve();stage=Path(sys.argv[2]).resolve()
with z.open('rb') as f:assert hashlib.file_digest(f,'sha256').hexdigest()=='7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834'
old={l.split(maxsplit=1)[1] for l in (h/'results/old-native-272.sha256').read_text().splitlines()}
new={l.split(maxsplit=1)[1] for l in (h/'results/separate-source-331.sha256').read_text().splitlines()}
m={}
with zipfile.ZipFile(z) as f:
 for i in f.infolist():
  if i.filename.startswith('source/native-evaluation/') and not i.is_dir():
   mode=i.external_attr>>16;assert stat.S_ISREG(mode) and stat.S_IMODE(mode) in (0o644,0o755)
   n=i.filename.removeprefix('source/');assert n not in m;m[n]=stat.S_IMODE(mode)
assert set(m)==old and len(m)==272
for n in sorted(new-old):
 line=subprocess.check_output(['git','-C',str(repo),'ls-files','--stage','--',n],text=True).strip()
 mode,_,rest=line.split(maxsplit=2);assert mode in ('100644','100755') and rest.split('\t')==['0',n]
 m[n]=int(mode,8)&0o777
manifest=''.join(f'{m[n]:03o}  {n}\n' for n in sorted(m)).encode()
assert len(m)==331 and sum(v==0o755 for v in m.values())==44
assert manifest==(h/'results/source-331.modes').read_bytes()==(stage/'source-modes.tsv').read_bytes()
files={str(q.relative_to(stage)) for q in (stage/'native-evaluation').rglob('*') if q.is_file()}
assert files==set(m);assert all(stat.S_IMODE((stage/n).stat().st_mode)==v and not (stage/n).is_symlink() for n,v in m.items())
print('PASS exact 272 archived old +59 tracked new modes, 331 file set, 44 executable/287 regular')
