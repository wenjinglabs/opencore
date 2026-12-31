#!/usr/bin/env python3
"""Validate final, signed, offline ARM64 renderer mechanism benchmark APK."""
import argparse, hashlib, json, re, struct, subprocess, tempfile, zipfile, zlib
from pathlib import Path, PurePosixPath
PACKAGE="io.opencore.rendererbench"
SYMBOL="Java_io_opencore_rendererbench_MainActivity_nativeRun"

def require(ok,msg):
    if not ok:raise ValueError(msg)
def cmd(*args):return subprocess.check_output([str(x) for x in args],text=True,stderr=subprocess.STDOUT)
def audit(apk,build_tools,notice_root):
    apk=apk.resolve();b=build_tools.resolve()
    badging=cmd(b/"aapt","dump","badging",apk)
    require(f"package: name='{PACKAGE}'" in badging,"package")
    require("sdkVersion:'29'" in badging and "targetSdkVersion:'35'" in badging,"API range")
    require("versionCode='1'" in badging and "versionName='0.1.0'" in badging,"version")
    require("application-debuggable" not in badging,"debuggable APP")
    require(f"launchable-activity: name='{PACKAGE}.MainActivity'" in badging,"launcher")
    xml=cmd(b/"aapt","dump","xmltree",apk,"AndroidManifest.xml")
    elements=re.findall(r"^\s*E: ([\w:-]+)",xml,re.M)
    require(set(elements)<= {"manifest","uses-sdk","application","activity","intent-filter","action","category"} and elements.count("activity")==1,"unexpected permission/component")
    for k in ("allowBackup","usesCleartextTraffic"):
        require(re.search(k+r"[^\n]*\(type 0x12\)0x0",xml),k)
    require(re.search(r"android:exported[^\n]*\(type 0x12\)0xffffffff",xml),"launcher exported")
    perm=cmd(b/"aapt2","dump","permissions",apk)
    require(not any("uses-permission" in x or "permission:" in x for x in perm.splitlines()),"permission requested")
    sig=cmd(b/"apksigner","verify","--verbose","--print-certs",apk)
    v2=cmd(b/"apksigner","verify","--verbose","--print-certs","--min-sdk-version","24","--max-sdk-version","27",apk)
    require("Verified using v2 scheme (APK Signature Scheme v2): true" in v2 and "Verified using v3 scheme (APK Signature Scheme v3): true" in sig,"v2+v3")
    require("Number of signers: 1" in sig,"signer count")
    sha_cert=re.search(r"Signer #1 certificate SHA-256 digest: ([a-f0-9]+)",sig).group(1)
    cmd(b/"zipalign","-c","-P","16","4",apk)
    with zipfile.ZipFile(apk) as z,apk.open("rb") as raw,tempfile.TemporaryDirectory() as tmp:
        names=z.namelist()
        require(len(names)==len(set(names)) and z.testzip() is None,"zip integrity")
        require("AndroidManifest.xml" in names and [n for n in names if n.endswith(".dex")]==["classes.dex"],"manifest or single dex")
        lib="lib/arm64-v8a/librendererbench.so"
        require([n for n in names if n.endswith(".so")]==[lib],"pure ARM64 ABI")
        allowed={"AndroidManifest.xml","resources.arsc","classes.dex",lib}
        assets={}
        for n in names:
            require(not n.startswith("/") and ".." not in PurePosixPath(n).parts and "\\" not in n,"unsafe zip path")
            if n in allowed or n.endswith("/"):continue
            if re.fullmatch(r"META-INF/(?:MANIFEST.MF|[\w-]+\.(?:SF|RSA|EC|DSA))",n):continue
            # No arbitrary assets: only textual/open-source license and provenance notices.
            require(re.fullmatch(r"assets/(?:licenses?|notices)/[\w.-]*(?i:license|copyright|notice|provenance|upstream-mit)[\w.-]*",n),f"unexpected APK member {n}")
            data=z.read(n)
            require(len(data)<=512*1024 and b"\0" not in data,"invalid notice payload")
            data.decode("utf-8")
            if notice_root:
                expected=notice_root/PurePosixPath(n).name
                require(expected.exists() and expected.read_bytes()==data,"notice content differs from known file")
            assets[n]=hashlib.sha256(data).hexdigest()
        d=z.read("classes.dex")
        require(re.fullmatch(rb"dex\n0[0-9]{2}\x00",d[:8]) and struct.unpack_from("<I",d,32)[0]==len(d),"DEX")
        require(hashlib.sha1(d[32:]).digest()==d[12:32] and (zlib.adler32(d[12:]) & 0xffffffff)==struct.unpack_from("<I",d,8)[0],"DEX checksum")
        require(b"Lio/opencore/rendererbench/MainActivity;" in d and b"nativeRun" in d,"missing native JNI class")
        i=z.getinfo(lib)
        raw.seek(i.header_offset);h=raw.read(30)
        lengths=struct.unpack_from("<HH",h,26);offset=i.header_offset+30+sum(lengths)
        require(i.compress_type==zipfile.ZIP_STORED and offset%16384==0,"stored library data not 16K aligned")
        e=z.read(i);require(e[:7]==b"\x7fELF\x02\x01\x01" and struct.unpack_from("<HH",e,16)==(3,183),"ARM64 ELF DSO")
        phoff=struct.unpack_from("<Q",e,32)[0];entsize,count=struct.unpack_from("<HH",e,54);alignments=[]
        for j in range(count):
            typ,flags,off,vaddr,_,filesz,memsz,align=struct.unpack_from("<IIQQQQQQ",e,phoff+j*entsize)
            if typ!=1:continue
            require(align>=16384 and (align & (align-1))==0 and (off-vaddr)%align==0,"ELF LOAD alignment")
            require(not ((flags&1) and (flags&2)) and off+filesz<=len(e) and filesz<=memsz,"segment flags/extent")
            alignments.append(align)
        require(len(alignments)>=2,"ELF LOAD count")
        so=Path(tmp)/"lib.so";so.write_bytes(e)
        sym=cmd("readelf","--dyn-syms","--wide",so)
        exports=[r.strip() for r in sym.splitlines() if "GLOBAL" in r and "DEFAULT" in r and " UND " not in r]
        require(sum(bool(re.search(r"\s"+SYMBOL+r"(?:\s|$)",r)) for r in exports)==1,"JNI export")
        needed=re.findall(r"\(NEEDED\).*\[(.*?)\]",cmd("readelf","-d",so))
        require(set(needed)<={"libc.so","libdl.so","libm.so","liblog.so","libandroid.so"},"unbundled dependencies")
    return {"sha256":hashlib.sha256(apk.read_bytes()).hexdigest(),"bytes":apk.stat().st_size,"signer_sha256":sha_cert,
            "package":PACKAGE,"versions":"1/0.1.0","min_sdk":29,"target_sdk":35,"permissions":[],"abi":"arm64-v8a",
            "elf_load_alignments":alignments,"native_zip_data_offset":offset,"global_default_exports":len(exports),"expected_jni_export":SYMBOL,
            "deps":needed,"notices_sha256":assets,"signature_v2_v3":True}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("apk",type=Path);p.add_argument("--build-tools",type=Path,required=True);p.add_argument("--notices",type=Path)
    a=p.parse_args();print(json.dumps(audit(a.apk,a.build_tools,a.notices),indent=2))
