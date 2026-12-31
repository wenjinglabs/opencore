#!/usr/bin/env python3
"""Run authored GameTest controls on an already-authorized, locally supplied pinned server.
The caller must explicitly accept Minecraft's EULA. No downloads or existing world deletion.
"""
import argparse, hashlib, json, pathlib, re, shutil, subprocess, sys, time
import xml.etree.ElementTree as ET
PIN = "6bce4ef400e4efaa63a13d5e6f6b500be969ef81"
SIZE = 57555044
def sha1(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha1").hexdigest()
def verify_report(report, returncode, cases, tick_limit):
    """Validate the exact authored test selector outcome, never emit raw XML."""
    if not report.is_file() or report.is_symlink() or report.stat().st_size>16384:
        raise RuntimeError("missing/oversize test report")
    root=ET.parse(report).getroot()
    if root.tag!="testsuite":
        raise RuntimeError("unexpected report root")
    tests=root.findall(".//testcase")
    observed={}
    if root.findall(".//error") or root.findall(".//skipped") or len(root.findall(".//failure"))!=sum(cases.values()):
        raise RuntimeError("unexpected aggregate report result")
    if len(tests)!=len(cases) or returncode!=sum(cases.values()):
        raise RuntimeError("unexpected testcase count or exit")
    for test in tests:
        name=test.get("name","")
        if not name.startswith("opencore:") or test.get("classname")!=name:
            raise RuntimeError("unexpected test identity")
        name=name.removeprefix("opencore:")
        if name in observed or name not in cases:
            raise RuntimeError("unexpected or duplicate testcase")
        expected=cases[name]
        failures=test.findall("failure")
        if len(failures)!=expected or len(list(test))!=expected:
            raise RuntimeError("unexpected testcase result")
        pattern=rf"\(-?\d+, -?\d+, -?\d+\) Didn't succeed or fail within {tick_limit} ticks"
        if expected and not all(re.fullmatch(pattern, f.get("message","")) for f in failures):
            raise RuntimeError("negative control failed for wrong reason")
        observed[name]=len(failures)
    if observed!=cases:
        raise RuntimeError("missing expected test result")
    return observed
def cli():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--server",type=pathlib.Path,required=True)
    p.add_argument("--work",type=pathlib.Path,required=True)
    p.add_argument("--java",default="java")
    p.add_argument("--suite",choices=("controls","circuits","all"),default="all")
    p.add_argument("--accept-eula",action="store_true",required=True)
    args=p.parse_args()
    jar=args.server.resolve(strict=True)
    if not jar.is_file() or jar.stat().st_size != SIZE or sha1(jar)!=PIN:
        p.error("server does not match local pinned 1.21.8 fixture")
    work=args.work.absolute()
    # Exclusive creation; never hand GameTest an existing universe.
    work.mkdir(mode=0o700,parents=False,exist_ok=False)
    local=work/"server.jar"
    shutil.copyfile(jar,local)
    if sha1(local)!=PIN:
        raise RuntimeError("copied server pin mismatch")
    (work/"eula.txt").write_text("eula=true\n",encoding="ascii")
    (work/"packs").mkdir()
    sources=pathlib.Path(__file__).resolve().parent
    result={"server_version":"1.21.8","server_sha1":PIN,"mode":"authored_block_based_gametest","runs":[]}
    batches=[]
    if args.suite in ("controls","all"):
        subprocess.run([sys.executable,"-B",str(sources/"author_pack.py"),str(work/"packs"/"opencore")],check=True,timeout=15)
        batches.extend((("positive","adjacent_accept",20,{"adjacent_accept":0}),
                        ("negative","disconnected_control",20,{"disconnected_control":1})))
    if args.suite in ("circuits","all"):
        subprocess.run([sys.executable,"-B",str(sources/"author_circuits.py"),str(work/"packs"/"circuits")],check=True,timeout=15)
        batches.append(("circuits","circuit_*",40,{"circuit_wire1":0,"circuit_wire15":0,
            "circuit_wire16":1,"circuit_gap":1,"circuit_repeater_east":1,"circuit_repeater_west":0}))
    for kind, selector, tick_limit, cases in batches:
        report=work/(kind+".xml"); universe=work/(kind+"-world")
        if report.exists() or report.is_symlink() or universe.exists() or universe.is_symlink():
            raise RuntimeError("refusing to replace prior report or world")
        start=time.monotonic()
        with (work/(kind+".log")).open("xb") as log:
            proc=subprocess.run([args.java,"-Xms256M","-Xmx1800M","-DbundlerMainClass=net.minecraft.gametest.Main",
                "-jar",str(local),"--packs",str(work/"packs"),"--report",str(report),
                "--tests","opencore:"+selector,"--universe",str(universe)],
                cwd=work,stdout=log,stderr=subprocess.STDOUT,timeout=150)
        elapsed=round(time.monotonic()-start,3)
        observed=verify_report(report,proc.returncode,cases,tick_limit)
        result["runs"].append({"batch":kind,"exit":proc.returncode,
          "expected_outcomes":observed,"wall_seconds":elapsed})
    result["status"]="all_expected_outcomes"
    print(json.dumps(result,indent=2))
if __name__=="__main__":cli()
