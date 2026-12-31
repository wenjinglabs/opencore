#!/usr/bin/env python3
"""Default exact parity plus four pressure/retirement checks, with the exact upstream Graveyard."""
import sys,argparse,csv,tempfile
from pathlib import Path
from replay import base,run,here,sha
pin='391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897'
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('baseline',type=Path);p.add_argument('candidate',type=Path);p.add_argument('--rustc',default='rustc');a=p.parse_args()
    assert sha(a.baseline)==base and sha(a.candidate)==pin
    with tempfile.TemporaryDirectory() as d:
        left=run(a.baseline,'baseline',Path(d),a.rustc)
        right=run(a.candidate,'candidate',Path(d),a.rustc,(here/'spare_extra.rs').read_text())
        assert len(left)==38 and len(right)==42 and left==right[4:]
        wr=csv.DictWriter(sys.stdout,fieldnames=['policy']+list(left[0]),lineterminator='\n');wr.writeheader()
        for x in right[:4]:wr.writerow(dict(policy='pressure_scenario',**x))
        for a,b in zip(left,right[4:]):wr.writerow(dict(policy='base',**a));wr.writerow(dict(policy='candidate',**b))
