#!/usr/bin/env python3
"""Generate exact pinned NRECIPE1+inventory and tag-alternative study in new dir."""
import argparse,hashlib,json
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent;S=D/'native-mod-recipes/src';M=D/'native-mod-manifest';C=D/'native-mod-crafting/crafting.rs';V=D/'state-registry-v2'
PINS={S/'lib.rs':'705618b5f71c56d3077c03a1da73a943a1cad855d58e5c3f48cb1c02efb40754',S/'fixtures.rs':'c9e0dfe04d5204d05ad8b4c8397bd0617cac5aaca87998b986090febe8132473',S/'inventory_tx.rs':'c46a1cc5342528f44bec34ffd187f5b55e480b6982116b3b6626e8ca80fcfd34',M/'manifest.rs':'c49335bcef65e6b17fbeb86ff4dc73d093d96a2f442e92e771e2f58f6d62d5f1',M/'samples/native-demo.nmod':'6ef89decb42152fc0decb9f7f1f6d6a14d339d1d7c6a24ae935134e12de30791',C:'24a242e4e29018d86d4e3f9c260208148aa3b10669c79d7581152d99e8c82938',V/'sha256.rs':'c5d788e81fe55f3a2733151b18762f2e61c82df6ba41bb39a2249a6ec8ba3c80',V/'registry.rs':'8e4e068abd7bed328ee4b905d9146575f86e2b1a71e7b20a10cdf0a50e7ec702',D/'mc-headless/rust-adapter/state_registry.rs':'2e4f54ebc462077f4fb30c033a10390e216afa65c015c5419c96eff225e4bdcc'}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);o=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
 o.mkdir(parents=True,exist_ok=False);s=(S/'lib.rs').read_text()
 # Same exact inventory adapter as original build.rs: only convert inner docs.
 inventory=''.join('//'+p[3:] if p.startswith('//!') else p for p in C.read_text().splitlines(keepends=True));(o/'inventory_core.rs').write_text(inventory)
 replacements={ '#[path="../../native-mod-manifest/manifest.rs"]':'#[path='+json.dumps(str(M/'manifest.rs'))+']', '#[path="../../state-registry-v2/sha256.rs"]':'#[path='+json.dumps(str(V/'sha256.rs'))+']', 'include!(concat!(env!("OUT_DIR"),"/inventory_core.rs"));':'include!("inventory_core.rs");','include!("inventory_tx.rs");':'include!('+json.dumps(str(S/'inventory_tx.rs'))+');','pub mod fixtures;':'#[path='+json.dumps(str(S/'fixtures.rs'))+']pub mod fixtures;'}
 for a,b in replacements.items():
  assert s.count(a)==1,a;s=s.replace(a,b)
 s+='\n'+(R/'extension.rs').read_text()
 if (R/'tests.rs').exists():s+='\n#[cfg(test)]#[path='+json.dumps(str(R/'tests.rs'))+']mod tag_tests;\n'
 (o/'lib.rs').write_text(s)
 for f in ('probe.rs','alloc_probe.rs','workload.rs'):
  if (R/f).is_file():(o/f).write_bytes((R/f).read_bytes())
if __name__=='__main__':main()
