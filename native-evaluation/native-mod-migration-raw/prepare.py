#!/usr/bin/env python3
"""Build additive study over exact pinned actual migration and codecs."""
import argparse,hashlib,json
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent;M=D/'native-mod-migration';V=D/'state-registry-v2'
PINS={
    M/'migration.rs':'55508117a9035fafdc8d716cd6422b4dcdbb3cc274106c5ac739272443593ef5',
    M/'tests.rs':'f765031daea78d287400c185f03daac771aa929a216368df2bcafc035770182d',M/'workload.rs':'56d67c136ad59db8378ce79e0da4290403b1050b14a83bd773d16683236c4c7e',
    D/'native-mod-manifest/manifest.rs':'c49335bcef65e6b17fbeb86ff4dc73d093d96a2f442e92e771e2f58f6d62d5f1',
    D/'native-mod-crafting/crafting.rs':'24a242e4e29018d86d4e3f9c260208148aa3b10669c79d7581152d99e8c82938',
    V/'registry.rs':'8e4e068abd7bed328ee4b905d9146575f86e2b1a71e7b20a10cdf0a50e7ec702',
    V/'sha256.rs':'c5d788e81fe55f3a2733151b18762f2e61c82df6ba41bb39a2249a6ec8ba3c80',
    D/'mc-headless/rust-adapter/state_registry.rs':'2e4f54ebc462077f4fb30c033a10390e216afa65c015c5419c96eff225e4bdcc',
}
def main():
    p=argparse.ArgumentParser();p.add_argument('directory',type=Path);o=p.parse_args().directory.resolve()
    for f,h in PINS.items():
        if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('approved source hash mismatch')
    o.mkdir(parents=True,exist_ok=False)
    s=(M/'migration.rs').read_text()
    repl={'#[path="../native-mod-manifest/manifest.rs"]':D/'native-mod-manifest/manifest.rs',
          '#[path="../native-mod-crafting/crafting.rs"]': D/'native-mod-crafting/crafting.rs',
          '#[path="../state-registry-v2/sha256.rs"]': V/'sha256.rs',
          '#[path="tests.rs"]':M/'tests.rs'}
    for a,b in repl.items():
        assert s.count(a)==1;s=s.replace(a,'#[path='+json.dumps(str(b))+']')
    s+='\n'+(R/'extension.rs').read_text()+'\n#[cfg(test)]#[path='+json.dumps(str(R/'tests.rs'))+']mod raw_tests;\n'
    (o/'lib.rs').write_text(s)
    for name in ('probe.rs','alloc_probe.rs','workload.rs'):
        if (R/name).is_file():(o/name).write_bytes((R/name).read_bytes())
    (o/'base_workload.rs').write_bytes((M/'workload.rs').read_bytes())
if __name__=='__main__':main()
