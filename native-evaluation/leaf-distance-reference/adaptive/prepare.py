#!/usr/bin/env python3
"""Append adaptive leaf experiment to exact pinned source in a fresh dir."""
import argparse,hashlib,json
from pathlib import Path
R=Path(__file__).resolve().parent;B=R.parent
PINS={B/'leaf.rs':'ab976bc5dadf00437b2c3889335830dabd6736c1db106d43ba0a2d917684ccab',B/'tests.rs':'be81e5ef6049cde86741b424bf844a47e5401362c85bcf44ac44c8c376ccc7c0',B/'results/vanilla-line.json':'57a335476c2f72b8533ee4f89e88eafa79dc483ddf4d757c4c8fb85ae0b93243'}
PINS.update({B/'workload.rs':'1caed73c3b559c51866b1cd699f914959b8278b0ecc2e0ea0f2f6d13c1b6820d',B/'verify_line.py':'b6e86addd98e425cb2fd9073dcdfab32cf2f7f47c79c0902d1c628a9540a4ab8'})
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);o=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
 o.mkdir(parents=True,exist_ok=False)
 s=(B/'leaf.rs').read_text();a='#[path="tests.rs"]';assert s.count(a)==1;s=s.replace(a,'#[path='+json.dumps(str(B/'tests.rs'))+']');s+='\n'+(R/'extension.rs').read_text()
 if (R/'tests.rs').is_file():s+='\n#[cfg(test)]#[path='+json.dumps(str(R/'tests.rs'))+']mod adaptive_tests;\n'
 (o/'leaf.rs').write_text(s)
 (o/'base_workload.rs').write_bytes((B/'workload.rs').read_bytes())
 for f in ('line.rs','probe.rs','alloc_probe.rs','workload.rs'):
  if (R/f).is_file():(o/f).write_bytes((R/f).read_bytes())
if __name__=='__main__':main()
