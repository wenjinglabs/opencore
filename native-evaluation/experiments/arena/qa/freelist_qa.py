#!/usr/bin/env python3
"""Independent same-output replay for the safe upper bound; no GPU/clock claims."""
import sys,argparse,csv,tempfile
from pathlib import Path
from replay import base,run,here,sha
pin='559e51e8ffbe442a4a645126eeac3094e99c78fb843afcd2936e165a0fd36b98'
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('baseline',type=Path);p.add_argument('candidate',type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
    assert sha(a.baseline)==base and sha(a.candidate)==pin
    extra=(here/'freelist_extra.rs').read_text()
    with tempfile.TemporaryDirectory() as d:
        left=run(a.baseline,'baseline',Path(d),a.rustc,extra)
        right=run(a.candidate,'candidate',Path(d),a.rustc,extra)
        assert len(left)==49 and left==right
        wr=csv.DictWriter(sys.stdout,fieldnames=['policy']+list(left[0]),lineterminator='\n')
        wr.writeheader()
        for a,b in zip(left,right):
            wr.writerow(dict(policy='base',**a));wr.writerow(dict(policy='candidate',**b))
