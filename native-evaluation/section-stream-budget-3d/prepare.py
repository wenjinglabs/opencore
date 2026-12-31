#!/usr/bin/env python3
"""Exact pinned 3D owner + additive budget gate; new scratch directory only."""
import argparse,hashlib,json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent
PINS={
 D/'section-payload-owner-3d/extension.rs':'0ef68baf2ebb0acb032ebbd296e180f5f3d492162fc834c3ec2ee6754b9c8d7d',
 D/'section-payload-owner-3d/prepare.py':'bb3eb369b6f49a1f87320ab464c57ab515a09eebfa56ee9017c31fe5e4cc0f39',
 D/'section-residency-3d/window.rs':'53d7ea6a14fc7f449e6cdbd551af8c57ebe0f1d736ad32254a26fd6d913d2f27',
}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
 subprocess.run([sys.executable,str(D/'section-payload-owner-3d/prepare.py'),str(out)],check=True)
 module=out/'owner.rs'
 with module.open('a') as f:
  f.write('\n#[path='+json.dumps(str(R/'budget.rs'))+']mod budget;\npub use budget::*;\n')
 if (R/'probe.rs').is_file():(out/'budget_probe.rs').write_bytes((R/'probe.rs').read_bytes())
if __name__=='__main__':main()
