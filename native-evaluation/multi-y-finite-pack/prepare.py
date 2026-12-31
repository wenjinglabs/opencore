#!/usr/bin/env python3
"""Exact frozen SWD2 source generation, add independent finite pack owner."""
from pathlib import Path
import sys, hashlib, subprocess, shutil
here=Path(__file__).resolve().parent; root=here.parent
pins={
'multi-y-durable-edit/results/SHA256SUMS':'0c424ea26303385d8ade898a74c3746dfb7b576e706ce75e83e0a35fa9b0db21',
'native-mod-manifest/manifest.rs':'c49335bcef65e6b17fbeb86ff4dc73d093d96a2f442e92e771e2f58f6d62d5f1',
'state-registry-v2/registry.rs':'8e4e068abd7bed328ee4b905d9146575f86e2b1a71e7b20a10cdf0a50e7ec702',
'state-registry-v2/sha256.rs':'c5d788e81fe55f3a2733151b18762f2e61c82df6ba41bb39a2249a6ec8ba3c80',
'mc-headless/rust-adapter/state_registry.rs':'2e4f54ebc462077f4fb30c033a10390e216afa65c015c5419c96eff225e4bdcc',
'native-mod-crafting/crafting.rs':'24a242e4e29018d86d4e3f9c260208148aa3b10669c79d7581152d99e8c82938',
'native-mod-manifest/samples/native-demo.nmod':'6ef89decb42152fc0decb9f7f1f6d6a14d339d1d7c6a24ae935134e12de30791',
}
def check(f,digest):
    if hashlib.sha256(f.read_bytes()).hexdigest()!=digest:raise SystemExit(f'source pin mismatch {f}')
for file,dig in pins.items():check(root/file,dig)
base=root/'multi-y-durable-edit'
for line in (base/'results/SHA256SUMS').read_text().splitlines():
    dig,file=line.split(maxsplit=1);check(base/file,dig)
out=Path(sys.argv[1]).resolve()
subprocess.run([sys.executable,str(base/'prepare.py'),str(out)],check=True)
# Validate the reviewed generated parent leaves before importing its unchanged core.
for line in (base/'results/generated.sha256').read_text().splitlines():
    dig,file=line.split(maxsplit=1);check(out/file,dig)
for f in pins:
    if f.startswith('multi-y-durable-edit/'):continue
    dst=out/f;dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(root/f,dst)
for f in ('pair.rs','finite.rs','finite_main.rs','verify_finite.rs','finite_arm.rs'):
    shutil.copyfile(here/f,out/f)
