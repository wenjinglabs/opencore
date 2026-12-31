#!/usr/bin/env python3
"""Compile actual exit method and exercise lock access during an intentionally paused last drop."""
import argparse,hashlib,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('base',type=Path);p.add_argument('candidate',type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
here=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
    wd=Path(tmp)
    for f,sha,label in [(a.base,'313273e9e15e69a797ada2d10c54c7063c7fe96d176769cd5edb872c6652dc48','base'),(a.candidate,'8b3921c88f3e2c774c46fbdf70a6a4e20cfbf97de85ce4f78bc1c8c4c245a318','candidate')]:
        raw=f.read_bytes()
        if hashlib.sha256(raw).hexdigest()!=sha:raise ValueError(f'wrong {label} source')
        s=raw.decode()
        i=s.index('    pub fn abort_generation(')
        src=s[i:s.index('\n    }',i)+6]
        q=s[s.index('struct Queued {'):s.index('struct Shared {')]
        code=(here/'abort_cases.rs').read_text().replace('/*DECL*/',q).replace('/*ABORT*/',src)
        file=wd/(label+'.rs');file.write_text(code)
        args=[a.rustc,'--edition=2024','-Copt-level=2',str(file),'-o',str(wd/label)]
        if label=='candidate':args+=['--cfg','candidate']
        subprocess.run(args,check=True);print(label,flush=True);subprocess.run([str(wd/label)],check=True)
