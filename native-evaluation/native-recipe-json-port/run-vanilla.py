#!/usr/bin/env python3
"""Original authored recipe load check on caller's already-authorized 1.21.8 server."""
import argparse,hashlib,json,pathlib,re,shutil,subprocess,sys
HERE=pathlib.Path(__file__).resolve().parent
GAMETEST=HERE.parent/"mc-headless/gametest"
PIN="6bce4ef400e4efaa63a13d5e6f6b500be969ef81"
SIZE=57555044
def sha1(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha1").hexdigest()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--server",type=pathlib.Path,required=True)
    p.add_argument("--work",type=pathlib.Path,required=True)
    p.add_argument("--accept-eula",action="store_true",required=True)
    p.add_argument("--java",default="java")
    a=p.parse_args();jar=a.server.resolve(strict=True)
    if not jar.is_file() or jar.stat().st_size!=SIZE or sha1(jar)!=PIN:p.error("wrong local server pin")
    work=a.work.absolute();work.mkdir(mode=0o700,parents=False,exist_ok=False)
    local=work/"server.jar";shutil.copyfile(jar,local)
    if sha1(local)!=PIN:raise RuntimeError("wrong copied server")
    (work/"eula.txt").write_text("eula=true\n",encoding="ascii")
    (work/"packs").mkdir()
    subprocess.run([sys.executable,"-B",str(GAMETEST/"author_pack.py"),str(work/"packs/opencore")],check=True,timeout=15)
    recipes=work/"packs/opencore/data/opencore/recipe";recipes.mkdir()
    for n in ("bridge_shaped.json","bridge_shapeless.json"):
        shutil.copyfile(HERE/"fixtures"/n,recipes/n)
    world=work/"new-world";report=work/"result.xml";log=work/"server.log"
    if any(x.exists() or x.is_symlink() for x in (world,report,log)):raise RuntimeError("refusing prior path")
    with log.open("xb") as f:
        proc=subprocess.run([a.java,"-Xms256M","-Xmx1800M","-DbundlerMainClass=net.minecraft.gametest.Main",
            "-jar",str(local),"--packs",str(work/"packs"),"--report",str(report),
            "--tests","opencore:adjacent_accept","--universe",str(world)],cwd=work,stdout=f,stderr=subprocess.STDOUT,timeout=150)
    sys.path.insert(0,str(GAMETEST))
    from run import verify_report
    result=verify_report(report,proc.returncode,{"adjacent_accept":0},20)
    if log.stat().st_size>4*1024*1024:raise RuntimeError("oversize log")
    text=log.read_text(encoding="utf-8")
    # Exact previously verified fixture baseline at this pinned server, with
    # the same original block test pack and no authored recipe additions.
    counts=re.findall(r"Loaded (\d+) recipes",text)
    if counts!=["1409"] or "All 1 required tests passed" not in text or "Game test server shutting down" not in text:
        raise RuntimeError("unexpected authored recipe load/test result")
    print(json.dumps({"server_version":"1.21.8","server_sha1":PIN,
      "baseline_recipe_count":1407,"actual_recipe_count":int(counts[0]),"authored_recipe_delta":2,
      "positive_control":result,"process_exit":proc.returncode,
      "scope":"actual vanilla loader only; no crafting or player execution","status":"ok"},indent=2))
if __name__=="__main__":main()
