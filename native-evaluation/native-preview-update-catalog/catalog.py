#!/usr/bin/env python3
"""Offline cold-update catalog for independently verified OpenCore preview APK/Core pairs."""
import argparse, hashlib, io, json, os, pathlib, re, stat, subprocess, tempfile, zipfile

PACKAGE="io.opencore.voxelpreview"
SIGNER="d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6"
REPO="https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation"
PREVIEW="lib/arm64-v8a/libvoxelpreview.so"
TYPED="lib/arm64-v8a/libtyped_core.so"
MAX_FILE=16*1024*1024
MAX_EXPANDED=64*1024*1024
CORE_FIXED={"README.txt","manifest.json",PREVIEW,TYPED,"include/typed_core.h",
    "licenses/Rust-LICENSE-APACHE","licenses/Rust-LICENSE-MIT","licenses/Rust-COPYRIGHT-library.html"}
FIELDS={"abi","android_min_api","apk_sha256","physical_install_tested","preview_lib_sha256",
        "repository","scope","source_remote_commit","source_tree","typed_core_lib_sha256",
        "typed_core_remote_commit","version"}

class Refused(ValueError): pass
def need(ok,reason):
    if not ok: raise Refused(reason)
def sha(data): return hashlib.sha256(data).hexdigest()
def hexstr(s,n):
    return isinstance(s,str) and re.fullmatch(r"[0-9a-f]{%d}"%n,s) is not None
def exact_json(data):
    need(len(data)<=8192,"manifest exceeds bound")
    def strict(pairs):
        result={}
        for k,v in pairs:
            need(k not in result,"duplicate manifest member");result[k]=v
        return result
    try:return json.loads(data.decode("utf-8"),object_pairs_hook=strict,
                          parse_constant=lambda _: (_ for _ in ()).throw(Refused("invalid constant")))
    except (UnicodeError,json.JSONDecodeError,RecursionError) as e:raise Refused("invalid manifest JSON") from e
def read_file(path):
    # O_NONBLOCK prevents a FIFO from hanging before the type check.
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK|os.O_CLOEXEC)
    try:
        st=os.fstat(fd)
        need(stat.S_ISREG(st.st_mode) and 0<st.st_size<=MAX_FILE,"input file bound or type")
        f=os.fdopen(fd,"rb");fd=-1
        with f:
            data=f.read(MAX_FILE+1);end=os.fstat(f.fileno())
            need(len(data)==st.st_size and (st.st_size,st.st_mtime_ns,st.st_ctime_ns)==
                 (end.st_size,end.st_mtime_ns,end.st_ctime_ns),"input changed")
            return data
    finally:
        if fd>=0:os.close(fd)
def archive(data,core):
    try:z=zipfile.ZipFile(io.BytesIO(data))
    except zipfile.BadZipFile as e:raise Refused("invalid ZIP") from e
    try:
        infos=z.infolist();names=[i.filename for i in infos]
        need(0<len(names)<=1024 and len(set(names))==len(names),"ZIP member count or duplicate")
        need(sum(i.file_size for i in infos)<=MAX_EXPANDED,"ZIP expansion bound")
        for i in infos:
            n=i.filename
            need(i.orig_filename==n and not i.is_dir() and re.fullmatch(r"[A-Za-z0-9._/-]+",n) and not n.startswith("/") and
                 all(t not in ("",".","..") for t in n.split("/")) and not i.flag_bits&1,
                 "unsafe ZIP path or member")
            need(stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG),"nonregular ZIP member")
            if core:
                need(n in CORE_FIXED or
                    n.startswith("source/native-evaluation/"),"unexpected Core member")
        need(z.testzip() is None,"ZIP checksum")
        return z
    except BaseException:
        z.close();raise
def tools_run(tools,name,*args):
    proc=subprocess.run([str(tools/name),*map(str,args)],stdin=subprocess.DEVNULL,
      stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=30,check=False,
      env={**os.environ,"LC_ALL":"C"})
    need(proc.returncode==0 and len(proc.stdout)<=65536,"Android tool refused artifact")
    return proc.stdout.decode("utf-8",errors="strict")
def apk_info(data,tools):
    with tempfile.TemporaryDirectory(prefix="opencore-catalog-") as tmp:
        p=pathlib.Path(tmp)/"candidate.apk";p.write_bytes(data)
        verify=tools_run(tools,"apksigner","verify","--verbose","--print-certs","--min-sdk-version","29",p)
        need(re.findall(r"^Number of signers: (\d+)$",verify,re.M)==["1"],"not exactly one signer")
        need(re.findall(r"^Signer #1 certificate SHA-256 digest: ([0-9a-fA-F]+)$",verify,re.M)==[SIGNER],
             "installed signer mismatch")
        need(re.findall(r"^Verified using v3 scheme .*: (true|false)$",verify,re.M)==["true"],"v3 not verified")
        badging=tools_run(tools,"aapt2","dump","badging",p)
        matches=re.findall(r"^package: name='([^']+)' versionCode='([0-9]+)' versionName='([^']+)'([^\n]*)$",badging,re.M)
        need(len(matches)==1,"ambiguous package")
        pkg,code,version,rest=matches[0]
        need(pkg==PACKAGE and re.fullmatch(r"0\.[1-9][0-9]{0,5}\.0",version) and
             code==version.split(".")[1] and not re.search(r"\b(?:split|versionCodeMajor)=",rest),"package/version mismatch")
        need(re.findall(r"^minSdkVersion:'([^']+)'$",badging,re.M)==["29"] and
             re.findall(r"^targetSdkVersion:'([^']+)'$",badging,re.M)==["35"],"SDK mismatch")
        need(re.findall(r"^native-code: (.+)$",badging,re.M)==["'arm64-v8a'"],"ABI mismatch")
        # This catalog intentionally supports the existing offline preview cohort.
        perms=tools_run(tools,"aapt2","dump","permissions",p)
        need(not re.search(r"^\s*uses-permission",perms,re.M),"permission policy changed")
        tools_run(tools,"zipalign","-c","-P","16","4",p)
    with archive(data,False) as z:
        need([n for n in z.namelist() if n.startswith("lib/")]==[PREVIEW],"APK native closure")
        item=z.getinfo(PREVIEW)
        need(item.compress_type==zipfile.ZIP_STORED,"native library compressed")
        native=z.read(PREVIEW)
    return {"version_code":int(code),"version_name":version,"apk_sha256":sha(data),
            "apk_bytes":len(data),"preview_sha256":sha(native)}
def core_info(data,apk):
    with archive(data,True) as z:
        need(CORE_FIXED.issubset(z.namelist()) and any(n.startswith("source/native-evaluation/") for n in z.namelist()),"missing Core closure member")
        m=exact_json(z.read("manifest.json"))
        need(isinstance(m,dict) and set(m)==FIELDS,"Core manifest fields")
        need(m["version"]==apk["version_name"] and m["abi"]=="arm64-v8a" and
             type(m["android_min_api"]) is int and m["android_min_api"]==29 and
             m["repository"]==REPO and m["physical_install_tested"] is False and
             isinstance(m["scope"],str) and len(m["scope"])<=1024,"Core identity")
        for k in ("source_remote_commit","source_tree","typed_core_remote_commit"):
            need(hexstr(m[k],40),"Core provenance format")
        for k in ("apk_sha256","preview_lib_sha256","typed_core_lib_sha256"):
            need(hexstr(m[k],64),"Core digest format")
        need(m["apk_sha256"]==apk["apk_sha256"] and
             m["preview_lib_sha256"]==apk["preview_sha256"]==sha(z.read(PREVIEW)) and
             m["typed_core_lib_sha256"]==sha(z.read(TYPED)),"Core/APK integrity mismatch")
        return {"core_sha256":sha(data),"core_bytes":len(data),
                "source_remote_commit":m["source_remote_commit"],"source_tree":m["source_tree"],
                "typed_core_sha256":m["typed_core_lib_sha256"]}
def pair(apk,core,tools):
    a=apk_info(apk,tools)
    return {**a,**core_info(core,a)}
PIN_FIELDS=(("apk_sha256",64),("core_sha256",64),("source_remote_commit",40),("source_tree",40))
def verify_pin_syntax(expected):
    need(set(expected)=={name for name,_ in PIN_FIELDS},"missing or extra release pin")
    for name,n in PIN_FIELDS:need(hexstr(expected[name],n),"invalid release pin syntax")
def verify_artifact_pins(apk,core,expected):
    verify_pin_syntax(expected)
    need(sha(apk)==expected["apk_sha256"] and sha(core)==expected["core_sha256"],
         "artifact bytes do not match independent release pins")
def verify_pair_pins(pair,expected):
    verify_pin_syntax(expected)
    need(all(pair[name]==expected[name] for name,_ in PIN_FIELDS),"pair provenance differs from verified release pins")
def catalog(previous,current,expected_previous,expected):
    verify_pair_pins(previous,expected_previous);verify_pair_pins(current,expected)
    need(current["version_code"]>previous["version_code"],"rollback or same version")
    return {"catalog_schema":1,"status":"offline_candidate_only","package":PACKAGE,"abi":"arm64-v8a",
      "min_api":29,"target_api":35,"signer_sha256":SIGNER,
      "previous_version_code":previous["version_code"],"previous":previous,"candidate":current,
      "preview_native_changed":previous["preview_sha256"]!=current["preview_sha256"],
      "typed_core_changed":previous["typed_core_sha256"]!=current["typed_core_sha256"],
      "installation_required_for_binary_update":True,"physical_install_tested":False,
      "deployment_performed":False}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for x in ("previous-apk","previous-core","candidate-apk","candidate-core","tools"):
        p.add_argument("--"+x,type=pathlib.Path,required=True)
    for x in ("apk-sha256","core-sha256","source-remote-commit","source-tree"):
        p.add_argument("--expected-"+x,required=True)
        p.add_argument("--previous-expected-"+x,required=True)
    a=p.parse_args()
    try:
        expected={k:getattr(a,"expected_"+k) for k,_ in PIN_FIELDS}
        expected_prev={k:getattr(a,"previous_expected_"+k) for k,_ in PIN_FIELDS}
        verify_pin_syntax(expected);verify_pin_syntax(expected_prev)
        pa,pc=read_file(a.previous_apk),read_file(a.previous_core)
        ca,cc=read_file(a.candidate_apk),read_file(a.candidate_core)
        verify_artifact_pins(pa,pc,expected_prev);verify_artifact_pins(ca,cc,expected)
        tools=a.tools.resolve(strict=True)
        prev=pair(pa,pc,tools);new=pair(ca,cc,tools)
        print(json.dumps(catalog(prev,new,expected_prev,expected),sort_keys=True,indent=2))
    except (Refused,OSError,ValueError,zipfile.BadZipFile,RuntimeError,subprocess.SubprocessError) as e:
        p.exit(2,"update catalog refused: "+(str(e) if isinstance(e,Refused) else "input/tool failure")+"\n")
if __name__=="__main__":main()
