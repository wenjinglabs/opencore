#!/usr/bin/env python3
"""Compile the pinned whole arena module under a logical buffer substitute, never a real GPU."""
from pathlib import Path
import argparse, hashlib, shutil, tempfile, subprocess
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("baseline",type=Path);p.add_argument("candidate",type=Path)
p.add_argument("--license",required=True,type=Path);p.add_argument("--notices",required=True,type=Path)
p.add_argument("--rustc",default="rustc")
p.add_argument("--android-object",action="store_true")
a=p.parse_args()
def verify(path,sha):
    data=path.read_bytes()
    if hashlib.sha256(data).hexdigest()!=sha:raise RuntimeError("SHA256 mismatch: "+str(path))
    return data
verify(a.license,"b4b374ae9d0f2d8f7be35c6783e41327431da3b5662605da9ba31493630621df")
verify(a.notices,"7bf1ee8b70db0c00f78cd152e653da8edab9a304a623870a5fb97ba57e07319a")
here=Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as tmp:
    td=Path(tmp)
    shutil.copyfile(here/"mock.rs",td/"mock.rs")
    for is_c,src,sha in [(False,a.baseline,"347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47"),(True,a.candidate,"391c8805e4f42a1148a3f208c217d144fac64e0dd562023a83c225f9b9502897")]:
        (td/"arena_with_tests.rs").write_bytes(verify(src,sha)+b"\n"+(here/"spare_probe.rs").read_bytes())
        flags=["--cfg","spare_candidate"] if is_c else []
        build=[a.rustc,"--edition=2024","-C","opt-level=2",*flags,str(td/"mock.rs")]
        subprocess.run([*build,"-o",str(td/"probe")],check=True)
        print("candidate" if is_c else "baseline", flush=True)
        subprocess.run([str(td/"probe")],check=True)
        if a.android_object:
            obj=td/"probe.o";subprocess.run([*build,"--target","aarch64-linux-android","--emit=obj","-o",str(obj)],check=True)
            b=obj.read_bytes()
            assert b[:6]==b"\x7fELF\x02\x01" and int.from_bytes(b[16:18],"little")==1 and int.from_bytes(b[18:20],"little")==183
            print("Android AArch64 mock relocatable object: OK",flush=True)
