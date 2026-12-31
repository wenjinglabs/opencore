#!/usr/bin/env python3
"""Independent audit of a signed, ARM64-only preview APK (no installation/network)."""
import argparse, hashlib, json, re, struct, subprocess, tempfile, zipfile, zlib
from pathlib import Path, PurePosixPath
KNOWN_PERMS = {"android.permission.INTERNET"}
KNOWN_SYSTEM = {"libc.so","libdl.so","libm.so","liblog.so","libandroid.so","libgcc.so","libstdc++.so","libEGL.so","libGLESv2.so","libGLESv3.so","libvulkan.so"}
def need(ok,msg):
    if not ok:raise ValueError(msg)
def cmd(*args):return subprocess.check_output([str(a) for a in args],text=True,stderr=subprocess.STDOUT)
def audit(apk,b,expected,min_api,target_api,diag,expected_jni,permissions):
    apk=apk.resolve();b=b.resolve()
    meta=cmd(b/"aapt","dump","badging",apk)
    need(f"package: name='{expected}'" in meta,"wrong package")
    need(f"sdkVersion:'{min_api}'" in meta and f"targetSdkVersion:'{target_api}'" in meta,"SDK")
    need("application-debuggable" not in meta,"debuggable APK")
    xml=cmd(b/"aapt","dump","xmltree",apk,"AndroidManifest.xml")
    elems=re.findall(r"^\s*E: ([\w:-]+)",xml,re.M)
    need(set(elems)<= {"manifest","uses-sdk","uses-permission","application","activity","intent-filter","action","category","meta-data"},"unexpected manifest component")
    perms=set(re.findall(r"uses-permission: name='([^']+)'",cmd(b/"aapt2","dump","permissions",apk)))
    need(perms==permissions and perms<=KNOWN_PERMS,f"unexpected permissions: {perms}")
    for f in ("allowBackup","usesCleartextTraffic"):
        need(re.search(f+r"[^\n]*\(type 0x12\)0x0",xml),f)
    # Enumerate each activity at the indentation of its start; only one, the named launcher, can be exported.
    activities=[]
    for m in re.finditer(r"^([ ]*)E: activity[^\n]*$",xml,re.M):
        depth=len(m.group(1).split("\n")[-1])
        lines=[]
        for line in xml[m.end():].splitlines():
            if line.strip() and len(line)-len(line.lstrip())<=depth:break
            lines.append(line)
        body="\n".join(lines)
        n=re.search(r'android:name[^\n]*="([^"]+)"',body)
        need(n,"name not found"); name=n.group(1)
        if name.startswith("."):name=expected+name
        elif "." not in name:name=expected+"."+name
        exp=re.search(r"android:exported[^\n]*\(type 0x12\)0x([a-f0-9]+)",body)
        need(exp,"explicit exported flag required")
        activities.append((name,int(exp.group(1),16)!=0))
    need(len(activities)>=2 and len(set(n for n,_ in activities))==len(activities),"activity layout")
    exported=[n for n,o in activities if o]
    need(len(exported)==1 and f"launchable-activity: name='{exported[0]}'" in meta,"unexpected exported activity")
    need((diag,False) in activities,"missing internal diagnostic Activity")
    sig=cmd(b/"apksigner","verify","--verbose","--print-certs",apk)
    v2=cmd(b/"apksigner","verify","--verbose","--print-certs","--min-sdk-version","24","--max-sdk-version","27",apk)
    need("Verified using v3 scheme (APK Signature Scheme v3): true" in sig and "Verified using v2 scheme (APK Signature Scheme v2): true" in v2,"v2/v3 signature")
    cert=re.search(r"Signer #1 certificate SHA-256 digest: ([a-f0-9]+)",sig).group(1)
    need("Number of signers: 1" in sig and "Number of signers: 1" in v2 and cert in v2,"signature identity")
    cmd(b/"zipalign","-c","-P","16","4",apk)
    native=[]
    with zipfile.ZipFile(apk) as z,apk.open("rb") as raw,tempfile.TemporaryDirectory() as td:
        names=z.namelist();need(len(names)==len(set(names)) and z.testzip() is None,"zip")
        need("AndroidManifest.xml" in names,"manifest")
        dexes=[n for n in names if n.endswith(".dex")]
        need(dexes==["classes.dex"],"single dex")
        dex=z.read(dexes[0])
        need(re.fullmatch(rb"dex\n0[0-9]{2}\x00",dex[:8]) and struct.unpack_from("<I",dex,32)[0]==len(dex),"DEX")
        need(hashlib.sha1(dex[32:]).digest()==dex[12:32] and (zlib.adler32(dex[12:])&0xffffffff)==struct.unpack_from("<I",dex,8)[0],"DEX checksums")
        for name,_ in activities:need(("L"+name.replace(".","/")+";").encode() in dex,"missing Activity DEX descriptor "+name)
        libs=[n for n in names if n.endswith(".so")]
        need(libs and all(re.fullmatch(r"lib/arm64-v8a/lib[\w-]+\.so",n) for n in libs),"ARM64-only native ABI")
        for i,n in enumerate(libs):
            info=z.getinfo(n);raw.seek(info.header_offset);x,y=struct.unpack_from("<HH",raw.read(30),26)
            offset=info.header_offset+30+x+y
            need(info.compress_type==zipfile.ZIP_STORED and offset%16384==0,"ZIP library data alignment")
            body=z.read(n);need(body[:7]==b"\x7fELF\x02\x01\x01" and struct.unpack_from("<HH",body,16)==(3,183),"AArch64 DSO")
            phoff=struct.unpack_from("<Q",body,32)[0];entsize,count=struct.unpack_from("<HH",body,54);alignments=[]
            for j in range(count):
                typ,flags,off,vaddr,_,filesz,memsz,align=struct.unpack_from("<IIQQQQQQ",body,phoff+j*entsize)
                if typ!=1:continue
                need(align>=16384 and (align&(align-1))==0 and (off-vaddr)%align==0,"PT_LOAD alignment")
                need(not ((flags&1) and (flags&2)) and off+filesz<=len(body) and filesz<=memsz,"LOAD flags/extent")
                alignments.append(align)
            need(alignments,"LOAD count")
            file=Path(td)/f"{i}.so";file.write_bytes(body)
            sym=cmd("readelf","--dyn-syms","--wide",file)
            exports=[r.split()[-1] for r in sym.splitlines() if "GLOBAL" in r and "DEFAULT" in r and " UND " not in r]
            dep=re.findall(r"\(NEEDED\).*\[(.*?)\]",cmd("readelf","-d",file))
            need(set(dep)<=KNOWN_SYSTEM|{PurePosixPath(x).name for x in libs},"unexpected dependencies")
            native.append(dict(name=n,load_alignments=alignments,data_offset=offset,exports=exports,needed=dep))
        all_exports=[e for s in native for e in s["exports"]]
        need(expected_jni in all_exports,"diagnostic JNI export missing")
        allowed={"AndroidManifest.xml","resources.arsc",*dexes,*libs}
        assets={}
        for n in names:
            need(not n.startswith("/") and ".." not in PurePosixPath(n).parts and "\\" not in n,"unsafe ZIP path")
            if n in allowed or n.endswith("/"):continue
            if re.fullmatch(r"META-INF/(?:MANIFEST.MF|[\w-]+\.(?:SF|RSA|EC|DSA))",n):continue
            if re.fullmatch(r"assets/(?:licenses?|notices)/[\w.-]*(?i:license|copyright|notice|provenance|upstream-mit)[\w.-]*",n):
                data=z.read(n);need(len(data)<=512*1024 and b"\0" not in data,"notice payload")
                data.decode("utf-8");assets[n]=hashlib.sha256(data).hexdigest();continue
            raise ValueError("unexpected APK member; manual review required: "+n)
    return {"apk_sha256":hashlib.sha256(apk.read_bytes()).hexdigest(),"bytes":apk.stat().st_size,"signer_sha256":cert,
            "package":expected,"min_sdk":min_api,"target_sdk":target_api,"permissions":sorted(perms),"activities":activities,"native":native,"notice_sha256":assets,"modern_signature_verified":True}
if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("apk",type=Path);p.add_argument("--build-tools",type=Path,required=True)
    p.add_argument("--package",required=True);p.add_argument("--min-api",type=int,default=29);p.add_argument("--target-api",type=int,default=35)
    p.add_argument("--diagnostic",required=True);p.add_argument("--jni",required=True);p.add_argument("--internet",action="store_true")
    a=p.parse_args();print(json.dumps(audit(a.apk,a.build_tools,a.package,a.min_api,a.target_api,a.diagnostic,a.jni,KNOWN_PERMS if a.internet else set()),indent=2))
