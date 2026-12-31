#!/usr/bin/env python3
"""Append derived-index experiment to exact pinned tag source."""
import argparse,hashlib,json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parent;T=R.parent
PINS={'prepare.py':'6628f59679c7f752cf8ae72879e82247560a03b556cf50ead51d8eabc55fcf7c','extension.rs':'3535580c393fefd1c95c08a2a293099a544475c1754bcfb4e0bac11161bdeca7','workload.rs':'0591268214d6fb9e66e1d4ac00c57ceb2bfde3fb55e39801087c7f9a855d40b2','tests.rs':'461bf282d91195283514f5472bd175d7c7960efe9e370bed5bf8bc025192e8dd'}
def main():
 p=argparse.ArgumentParser();p.add_argument('directory',type=Path);o=p.parse_args().directory.resolve()
 for n,h in PINS.items():
  if hashlib.sha256((T/n).read_bytes()).hexdigest()!=h:raise SystemExit('approved tag source hash mismatch')
 subprocess.run([sys.executable,str(T/'prepare.py'),str(o)],check=True)
 s=(o/'lib.rs').read_text()+'\n'+(R/'extension.rs').read_text()
 s+='\n#[cfg(test)]#[path='+json.dumps(str(R/'tests.rs'))+']mod anchor_tests;\n';(o/'lib.rs').write_text(s)
 # Original synthetic workloads copied byte-identical except addition of
 # one case: all shapeless overlap singleton anchor + unique 16-member set.
 w=(o/'workload.rs').read_text()
 replacements={
 'pub const CASES:[Case;5]=':'pub const CASES:[Case;6]=',
 ' Case{name:"exactish",rules:64,kind:4},':' Case{name:"exactish",rules:64,kind:4},\n Case{name:"overlap_wide",rules:48,kind:5},',
 '    _=>unreachable!()':'    5=>{let t=add_tag(tags_o,o,&format!("x{i:03}"),16);(0,vec![choice(common,1),tag(t,2)])}\n    _=>unreachable!()',
 }
 for a,b in replacements.items():
  assert w.count(a)==1,a;w=w.replace(a,b)
 (o/'workload.rs').write_text(w)
 for n in ('probe.rs','alloc_probe.rs'):
  if (R/n).exists():(o/n).write_bytes((R/n).read_bytes())
if __name__=='__main__':main()
