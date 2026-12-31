#!/usr/bin/env python3
"""Generate pinned flat+mutable grouped SWD1 plus explicit boundary selector."""
import argparse,hashlib,json
from pathlib import Path
ROOT=Path(__file__).resolve().parent
BASE=ROOT.parent
GROUP=BASE/"mutable-grouped"
PINS={BASE/"delta.rs":"8b262a8c04313db30cb64659c6e2274cfc869a240cde0c186f35bba7193a6088",
      BASE/"prepared.rs":"d763ca0489fd14bf405443eb28ccfeb8a1795e4815a305baaa5b26e33692d0a2",
      BASE.parent/"cold-section-codec/crc.rs":"a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9",
      GROUP/"extension.rs":"2aec4629cd368ce9c320b825eef771778cae8e2c9ae9e7af76226c895f6da34f",
      GROUP/"tests.rs":"0543496293767f21089150319b7aab58b43def942f6a75e5f980db6c8ccc6f02"}
def main():
    p=argparse.ArgumentParser();p.add_argument("directory",type=Path);out=p.parse_args().directory.resolve()
    for file,digest in PINS.items():
        if hashlib.sha256(file.read_bytes()).hexdigest()!=digest:raise SystemExit("approved source hash mismatch")
    out.mkdir(parents=True,exist_ok=False)
    s=(BASE/"delta.rs").read_text()
    for a,f in [('#[path="../cold-section-codec/crc.rs"]',BASE.parent/"cold-section-codec/crc.rs"),('#[path="prepared.rs"]',BASE/"prepared.rs")]:
        assert s.count(a)==1;s=s.replace(a,'#[path='+json.dumps(str(f))+']')
    s+='\n'+(GROUP/"extension.rs").read_text()+'\n#[cfg(test)]#[path='+json.dumps(str(GROUP/"tests.rs"))+']mod mutable_group_tests;\n'
    s+='\n'+(ROOT/"extension.rs").read_text()+'\n#[cfg(test)]#[path='+json.dumps(str(ROOT/"tests.rs"))+']mod adaptive_cold_tests;\n'
    (out/"delta.rs").write_text(s)
    for f in ("probe.rs","alloc_probe.rs","workload.rs"):
        if (ROOT/f).is_file():(out/f).write_bytes((ROOT/f).read_bytes())
    print(out)
if __name__=="__main__":main()
