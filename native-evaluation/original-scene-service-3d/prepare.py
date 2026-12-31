#!/usr/bin/env python3
"""Frozen integrated scene + isolated bounded original scene service."""
import argparse,hashlib,subprocess,sys,shutil
from pathlib import Path
R=Path(__file__).resolve().parent;D=R.parent;S=D/'section-scene-transition-3d'
PINS={
 S/'prepare.py':'49244adc13b034039f01334462788c915784a2eafc9b3ef61909012fbdb6e908',
 S/'scene_budget.rs':'a774e80c195117cd5f97a0ed58810c088884a6cc2b848478cda157fb77d1335f',
 S/'scene_view.rs':'611bf644ad1b5710399848e054b0f8e7b3d6eece4bf380e9b99460bde3062b13',
}
p=argparse.ArgumentParser();p.add_argument('directory',type=Path);out=p.parse_args().directory.resolve()
for f,h in PINS.items():
 if hashlib.sha256(f.read_bytes()).hexdigest()!=h:raise SystemExit('source pin mismatch')
subprocess.run([sys.executable,str(S/'prepare.py'),str(out)],check=True)
for f in ('original.rs','presenter.rs','service.rs','check.rs','probe.rs'):
 shutil.copyfile(R/f,out/('service_check.rs' if f=='check.rs' else 'service_probe.rs' if f=='probe.rs' else f))
