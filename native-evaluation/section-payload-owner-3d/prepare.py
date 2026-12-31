#!/usr/bin/env python3
"""Generate pinned 3D planner plus actual MCC1 payload owner in a new directory."""
import argparse,hashlib,json
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent
PINS={D/'section-residency-3d/window.rs':'53d7ea6a14fc7f449e6cdbd551af8c57ebe0f1d736ad32254a26fd6d913d2f27',D/'cold-section-codec/codec.rs':'7a23d91a2fb47a538515e7e9edeed8ed3c8403769f870ee8042d4efcb786030a',D/'cold-section-codec/crc.rs':'a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9'}
PINS.update({'state-registry-v2/registry.rs':'8e4e068abd7bed328ee4b905d9146575f86e2b1a71e7b20a10cdf0a50e7ec702','state-registry-v2/sha256.rs':'c5d788e81fe55f3a2733151b18762f2e61c82df6ba41bb39a2249a6ec8ba3c80','mc-headless/rust-adapter/state_registry.rs':'2e4f54ebc462077f4fb30c033a10390e216afa65c015c5419c96eff225e4bdcc'})
# Resolve additional pinned modules relative to native-evaluation.
PINS={D/k if isinstance(k,str) else k:v for k,v in PINS.items()}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
 out.mkdir(parents=True,exist_ok=False)
 s=(D/'section-residency-3d/window.rs').read_text()+'\n#[allow(dead_code)]#[path='+json.dumps(str(D/'cold-section-codec/codec.rs'))+']pub mod codec;\n'+(R/'extension.rs').read_text()
 if (R/'tests.rs').exists():s+='\n#[cfg(test)]#[path='+json.dumps(str(R/'tests.rs'))+']mod owner_tests;\n'
 (out/'owner.rs').write_text(s)
 for f in ('probe.rs','alloc_probe.rs','workload.rs'):
  if (R/f).is_file():(out/f).write_bytes((R/f).read_bytes())
 print(out)
if __name__=='__main__':main()
