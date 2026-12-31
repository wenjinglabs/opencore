#!/usr/bin/env python3
"""Exercise exact optional snapshot method against id-tagged regions and a sorted-set oracle."""
import argparse,hashlib,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('candidate',type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
raw=a.candidate.read_bytes()
if hashlib.sha256(raw).hexdigest()!='cf333b2551d7903ba0591ee43a221d4fb38633d43477d72014c89a178fa5dda6':raise ValueError('wrong diagnostic source')
s=raw.decode();src=s[s.index('#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\npub struct MeshQueueSnapshot'):s.index('mod forced_cover;',s.index('pub struct MeshQueueSnapshot'))];q=s[s.index('struct Queued {'):s.index('struct Shared {')]
code=(Path(__file__).resolve().parent/'census_cases.rs').read_text().replace('/*DECL*/',q+src)
with tempfile.TemporaryDirectory() as t:
 t=Path(t);f=t/'test.rs';f.write_text(code);subprocess.run([a.rustc,'--edition=2024','-Copt-level=2',str(f),'-o',str(t/'test')],check=True);subprocess.run([str(t/'test')],check=True)
