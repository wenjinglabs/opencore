#!/usr/bin/env python3
"""Generate pinned indexed heap and bounded STQ1 snapshot in a fresh dir."""
import argparse,hashlib,json
from pathlib import Path
ROOT=Path(__file__).resolve().parent;BASE=ROOT.parent/'indexed-heap';CRC=ROOT.parent.parent/'cold-section-codec/crc.rs'
PINS={BASE/'heap.rs':'403d5868c07a56c52b57db2943793e413086102c2b49230d65ca09f315864d95',BASE/'tests.rs':'eef7ff33bb8d094581623a86f43e9feb5acacb8c23306b3533afd046a9aff374',BASE.parent/'queue.rs':'ec9e938d73487ff8d089e0a79141f7c2f42ae9854e7c125d4ae6c35199080303',CRC:'a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9'}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);o=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
 o.mkdir(parents=True,exist_ok=False)
 s=(BASE/'heap.rs').read_text()
 for a,f in [('#[path="../queue.rs"]',BASE.parent/'queue.rs'),('#[path="tests.rs"]',BASE/'tests.rs')]:
  assert s.count(a)==1;s=s.replace(a,'#[path='+json.dumps(str(f))+']')
 s+='\n#[path='+json.dumps(str(CRC))+']mod snapshot_crc;\n'+(ROOT/'extension.rs').read_text()
 if (ROOT/'tests.rs').is_file():s+='\n#[cfg(test)]#[path='+json.dumps(str(ROOT/'tests.rs'))+']mod snapshot_tests;\n'
 (o/'heap.rs').write_text(s)
 for f in ('probe.rs','alloc_probe.rs','workload.rs'):
  if (ROOT/f).is_file():(o/f).write_bytes((ROOT/f).read_bytes())
 print(o)
if __name__=='__main__':main()
