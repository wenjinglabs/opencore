#!/usr/bin/env python3
"""Compile independently generated oracle against exact paired Padded fill and real palette/light accessors."""
import argparse,hashlib,os,pathlib,subprocess,tempfile,sys,shutil
p=argparse.ArgumentParser()
p.add_argument("source_dir",type=pathlib.Path);p.add_argument("prepare_dir",type=pathlib.Path)
p.add_argument("--rustc",default=os.environ.get("RUSTC","rustc"));a=p.parse_args()
pins={
 "LICENSE":"e959a076e9fa4b8c1fcf990b2253a935da5bb5f4","THIRD_PARTY_NOTICES.md":"41447943ece1582ebb10722ef9e9c85cb4f6fe7d",
 "mesher.rs":"9c87aecdaed8b44b4f7e5f913294019a64f7a120","chunk.rs":"ff1884628868f75e26c1be79189c70f89411b6e9",
 "storage.rs":"62e0ef8e01bd15b4b10919333766a0b828437d74","paletted.rs":"8a6957ead1cc8411bbed8ace7f1a21d2c57de65d"}
def blob(raw):return hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()
for name,h in pins.items():assert blob((a.source_dir/name).read_bytes())==h
with tempfile.TemporaryDirectory() as d:
 d=pathlib.Path(d)
 subprocess.run([sys.executable,str(a.prepare_dir/"prepare.py"),"--source-dir",str(a.source_dir),"--out-dir",str(d)],check=True)
 assert blob((d/"candidate.rs").read_bytes())=="caeadad09079723b769e2595a7cfe124b92679ec"
 shutil.copyfile(pathlib.Path(__file__).with_name("padding_oracle.rs"),d/"independent.rs")
 subprocess.run([a.rustc,"--edition=2024","-Copt-level=2","-Coverflow-checks=yes",str(d/"independent.rs"),"-o",str(d/"qa")],check=True)
 subprocess.run([str(d/"qa")],check=True)
