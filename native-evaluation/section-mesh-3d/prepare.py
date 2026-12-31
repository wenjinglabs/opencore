#!/usr/bin/env python3
"""Generate a fresh build tree from pinned actual 3D owner and original faces."""
from pathlib import Path
import argparse, hashlib, json, shutil, subprocess, sys, re
R=Path(__file__).resolve().parent;D=R.parent
PINS={
 "section-payload-owner-3d/prepare.py":"bb3eb369b6f49a1f87320ab464c57ab515a09eebfa56ee9017c31fe5e4cc0f39",
 "section-payload-owner-3d/extension.rs":"0ef68baf2ebb0acb032ebbd296e180f5f3d492162fc834c3ec2ee6754b9c8d7d",
 "unified-slot-game/faces.rs":"08e980290425a6d4e2f6a10b2d2c473210cea75a9aef76e8caf63334f0578bb7",
 "unified-slot-game/egl_helpers.rs":"e9b2c3bae8a2fd21feeda440e406f1e88fdba093a0fa04256ae9cc594503b852",
 "voxel-opt/native/world.rs":"cff8557184b240e499ba461b2d34d0114e76f523f8f42ca90a040d9707dbf926",
 "voxel-opt/native/render.rs":"7554506e51b56d794a275399d6c2d5f8a6b6edfddb778ea6449db4e362534323",
 "signed-section-game/section_play.rs":"5ed2ab260df498c01cc22e74385e2984cffd5efcc28ce44c9cfcf2186a274432",
 "streaming-playable-host/gl_common.rs":"330b2bb0b74525bb8a0949e8d9614219a187aee9ecf0d3e666966bc409c75e77",
}
def main():
 p=argparse.ArgumentParser();p.add_argument("directory",type=Path);out=p.parse_args().directory.resolve()
 for f,h in PINS.items():
  if hashlib.sha256((D/f).read_bytes()).hexdigest()!=h:raise SystemExit("source pin mismatch "+f)
 # Existing owner generator validates its own planner+codec/registry pins.
 subprocess.run([sys.executable,str(D/"section-payload-owner-3d/prepare.py"),str(out)],check=True)
 for f in R.glob("*.rs"):shutil.copyfile(f,out/f.name)
 for f in ["unified-slot-game/faces.rs","unified-slot-game/egl_helpers.rs","streaming-playable-host/gl_common.rs"]:
  shutil.copyfile(D/f,out/Path(f).name)
 s=(D/"signed-section-game/section_play.rs").read_text()
 a=re.search(r"pub const ORIGINAL:\[&str;8\]=\[(.*?)\];",s,re.S)
 b=re.search(r'pub const UNSUPPORTED:&str="[^"]+";',s)
 assert a and b
 (out/"materials.rs").write_text(a.group(0)+"\n"+b.group(0)+"\n")
 (out/"paths.rs").write_text("#[path="+json.dumps(str(D/"voxel-opt/native/world.rs"))+"]pub mod world;\n#[path="+json.dumps(str(D/"voxel-opt/native/render.rs"))+"]mod flat_render;\n")
if __name__=="__main__":main()
