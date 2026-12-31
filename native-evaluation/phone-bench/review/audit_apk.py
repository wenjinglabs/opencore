#!/usr/bin/env python3
"""Read-only signature/manifest/ELF/ZIP release gate; Android SDK build-tools on PATH (or --tools)."""
import argparse, hashlib, pathlib, re, shutil, struct, subprocess, zipfile
P=argparse.ArgumentParser(); P.add_argument("apk", type=pathlib.Path); P.add_argument("--tools", type=pathlib.Path)
a=P.parse_args()
def require(f, reason):
    if not f: raise SystemExit("FAIL: "+reason)
def tool(name, *args):
    exe=str(a.tools/name) if a.tools else shutil.which(name)
    require(exe, "missing Android SDK tool "+name)
    return subprocess.check_output([exe,*args],text=True,stderr=subprocess.STDOUT)
def sha(b): return hashlib.sha256(b).hexdigest()
print("apk_sha256",sha(a.apk.read_bytes()),"bytes",a.apk.stat().st_size)
sig=tool("apksigner","verify","--verbose","--print-certs",str(a.apk))
print(sig.strip())
require(re.search(r'Verified using v[23] scheme .*: true',sig),"requires v2 or v3 signature")
meta=tool("aapt","dump","badging",str(a.apk))
for line in meta.splitlines():
    if line.startswith(("package:","sdkVersion:","targetSdkVersion:","native-code:","launchable-activity:","uses-permission:")): print(line)
require("package: name='com.wenjinglabs.opencorebench'" in meta,"unexpected application ID")
require("sdkVersion:'26'" in meta and "targetSdkVersion:'35'" in meta,"unexpected min/target SDK")
require("native-code: 'arm64-v8a'" in meta,"ARM64 ABI missing")
xml=tool("aapt","dump","xmltree",str(a.apk),"AndroidManifest.xml")
elements=re.findall(r'^\s*E: ([\w-]+)',xml,re.M)
require(set(elements)<=set("manifest uses-sdk application activity intent-filter action category".split()),f"new manifest surface, review: {elements}")
require(elements.count("activity")==1 and "android.intent.action.MAIN" in xml and "android.intent.category.LAUNCHER" in xml,"unexpected entrypoints")
require("uses-permission" not in xml and "android.permission." not in xml and "application-debuggable" not in meta,"permissions or debug mode found")
print("manifest elements:",",".join(elements))
with zipfile.ZipFile(a.apk) as z, a.apk.open("rb") as f:
    names=z.namelist(); require(len(set(names))==len(names),"duplicate ZIP entry")
    require(z.testzip() is None,"ZIP CRC failure")
    native=[]; payloads=[]
    for i in z.infolist():
        n=i.filename
        require(not n.startswith('/') and '..' not in n.split('/'),"unsafe entry name")
        if i.is_dir(): continue
        if n.endswith(".so"):
            require(re.fullmatch(r"lib/arm64-v8a/lib[\w-]+\.so",n),f"unexpected native member {n}"); native.append(n)
            b=z.read(i);require(b[:6]==b"\x7fELF\x02\x01",f"not little-endian ELF64: {n}")
            typ,m=struct.unpack_from("<HH",b,16);require((typ,m)==(3,183),f"not AArch64 DSO: {n}")
            off=struct.unpack_from("<Q",b,32)[0];sz,count=struct.unpack_from("<HH",b,54)
            align=[]
            for j in range(count):
                kind,flags,o,va,_,fs,ms,al=struct.unpack_from("<IIQQQQQQ",b,off+j*sz)
                if kind==1:
                    require(al>=16384 and not al&(al-1) and (o-va)%al==0 and not (flags&1 and flags&2),f"bad PT_LOAD {j}: {n}")
                    align.append(al)
                if kind==0x6474e551:require(not flags&1,f"executable stack: {n}")
            require(align,f"ELF without PT_LOAD: {n}")
            f.seek(i.header_offset+26);flen,xlen=struct.unpack("<HH",f.read(4));dataoff=i.header_offset+30+flen+xlen
            print("so",n,sha(b),"PT_LOAD",align,"zip-method",i.compress_type,"offset",dataoff,"aligned16k",dataoff%16384==0)
            if i.compress_type==0 and dataoff%16384!=0: require(re.search(r'android:extractNativeLibs[^\n]*0xffffffff',xml),"unaligned direct-mapped DSO without extraction")
        else:
            payloads.append(n)
            require(n in {"AndroidManifest.xml","classes.dex","resources.arsc"} or n.startswith("META-INF/") and re.fullmatch(r'META-INF/(MANIFEST\.MF|[^/]+\.(RSA|DSA|EC|SF))',n,re.I) or n.startswith("assets/") and re.search(r'(license|notice|attribution|provenance|copying)',n,re.I) and i.file_size<=2_000_000,f"unexpected payload: {n}")
            if n.startswith("assets/"):z.read(i).decode("utf-8",errors="strict")
    print("payloads",','.join(payloads))
    require(native and "AndroidManifest.xml" in names and "classes.dex" in names and any(n.startswith("assets/") for n in names),"missing DSO/dex/manifest/notices")
print("PASS; static packaging gate only, not a real phone or installation test.")
