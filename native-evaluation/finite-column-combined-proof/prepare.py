#!/usr/bin/env python3
from pathlib import Path
import hashlib,shutil,stat,sys,subprocess
h=Path(__file__).resolve().parent;root=h.parent.parent
r=root/'native-evaluation/voxel-opt/release-025-native-preparation/results';out=Path(sys.argv[1]).resolve()
assert not out.exists() and root not in out.parents
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def ck(p,v):
 assert p.is_file() and not p.is_symlink() and sha(p)==v,('pin',p.name)
def copy(p,q,mode=None):
 q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(p.read_bytes())
 if mode is not None:q.chmod(mode)
def safe(s):
 p=Path(s);assert not p.is_absolute()and '..'not in p.parts;return p
manifest=r/'separate-source-331.sha256';modes=r/'source-331.modes'
ck(manifest,'5208ee2fb795f83f2ed3dda6697e5799af3219d0c06dded8a56a91f15ef5d61d')
ck(modes,'bd7d9076727a467a904d47ea322be18206241ad522cb1cb5fc989b10ff287ac8')
v27=root/'native-evaluation/voxel-opt/release-027-version-preparation/results/SHA256SUMS'
ck(v27,'24f7d31114b0d77a39c203a4b0afa9743f501792c752c42e06e7141b471dc413')
# Native selected331 leaves identical in current .27 checkout, no package
# changes. The version-preparation proof is a separate frozen source gate.
for line in v27.read_text().splitlines():
 v,p=line.split(maxsplit=1);ck(v27.parent.parent/safe(p),v)
mm={safe(p):int(v,8)for v,p in(line.split(maxsplit=1)for line in modes.read_text().splitlines())}
rows={safe(p):v for v,p in (line.split(maxsplit=1)for line in manifest.read_text().splitlines())}
assert len(rows)==len(mm)==331 and rows.keys()==mm.keys()
out.mkdir(parents=True)
for p,v in rows.items():
 src=root/p;ck(src,v);copy(src,out/p,mm[p]);ck(out/p,v)
 assert stat.S_IMODE((out/p).stat().st_mode)==mm[p]
actual={p.relative_to(out)for p in (out/'native-evaluation').rglob('*')if p.is_file()}
assert actual==rows.keys()
copy(manifest,out/'source-closure.sha256');copy(modes,out/'source-modes.txt')
# Freeze the two exact auxiliary evidence directories for invoking the
# approved generator twice from independent source clones. These are not
# part of selected native331 leaves or compiled source inputs except the
# precisely hash-pinned prepare scripts/fragment. No raw game/user data.
aux={}
for name,pin,count in [('finite-materialize-direct','5fe3e0f7aa13a9aaffdf39ac6edd1a9dcb8b62beade35fffe50c75cd531c0894',21),
                       ('finite-column-materialize','b891488c816b24c4db12286eb2f7a4fe81b05597a2d4cfeb5ccab8b0af903a54',25)]:
 d=root/'native-evaluation'/name;m=d/'results/SHA256SUMS';ck(m,pin)
 vv=m.read_text().splitlines();assert len(vv)==count
 for line in vv:
  v,f=line.split(maxsplit=1);f=safe(f);src=d/f;ck(src,v);p=src.relative_to(root)
  assert p not in rows and p not in aux;copy(src,out/p);aux[p]=v
 p=m.relative_to(root);copy(m,out/p);aux[p]=pin
p=manifest.relative_to(root);assert p not in rows;copy(manifest,out/p);aux[p]=sha(manifest)
(out/'aux-proof.sha256').write_text(''.join(f'{v}  {p}\n'for p,v in sorted(aux.items())))
for p,v in rows.items():ck(out/p,v)
for p,v in aux.items():ck(out/p,v)
actual={p.relative_to(out)for p in (out/'native-evaluation').rglob('*')if p.is_file()}
assert actual==rows.keys()|aux.keys() and len(aux)==49
print('PASS exact selected .27 native331 content/modes and separately allowlisted49 helper/proof leaves, no native source modified')
