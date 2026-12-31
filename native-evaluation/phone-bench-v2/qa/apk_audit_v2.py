#!/usr/bin/env python3
"""Offline audit for the single-activity, ARM64-only asset-free bench APK."""
import argparse
import hashlib
import json
import re
import struct
import subprocess
import tempfile
from pathlib import Path, PurePosixPath
import zipfile
import zlib

PKG = "com.wenjinglabs.opencorebench.adaptive"
JNI = "Java_com_wenjinglabs_opencorebench_adaptive_MainActivity_nativeRun"

def require(condition, message):
    if not condition:
        raise ValueError(message)

def run(*cmd):
    return subprocess.check_output([str(c) for c in cmd], text=True, stderr=subprocess.STDOUT)

def audit(apk, tools):
    # Android SDK binaries consume only the signed APK; this is not an install.
    dump = run(tools / "aapt", "dump", "badging", apk)
    require(f"package: name='{PKG}'" in dump, "unexpected application ID")
    require("versionCode='2'" in dump and "versionName='0.2.0'" in dump, "wrong APK version")
    require("sdkVersion:'26'" in dump and "targetSdkVersion:'35'" in dump, "SDK mismatch")
    require(f"launchable-activity: name='{PKG}.MainActivity'" in dump, "missing launcher")
    manifest = run(tools / "aapt", "dump", "xmltree", apk, "AndroidManifest.xml")
    permissions=run(tools/"aapt","dump","permissions",apk)
    declared=re.findall(r"uses-permission[^:]*: name='([^']+)'",permissions)
    permitted={"android.permission.INTERNET","android.permission.REQUEST_INSTALL_PACKAGES"}
    require(set(declared)==permitted and len(declared)==len(set(declared)),f"wrong permissions {declared}")
    require(not re.search(r"^\s*E: (?:permission|service|receiver) ", manifest, re.M), "unexpected component")
    providers=re.findall(r"^\s*E: provider [^\n]*\n((?:[ \t]+A:[^\n]*\n)+)",manifest,re.M)
    require(len(providers)==1,"expected single verified-file provider")
    provider=providers[0]
    require("UpdateFileProvider" in provider and PKG+".updatefiles" in provider and re.search(r"exported[^\n]*\(type 0x12\)0x0",provider) and re.search(r"grantUriPermissions[^\n]*\(type 0x12\)0x(?:ffffffff|1)",provider),"private read-grant provider expected")
    require(len(re.findall(r"^\s*E: activity ",manifest,re.M))==1, "expected one activity")
    require(re.search(r"allowBackup[^\n]*\(type 0x12\)0x0", manifest), "backup should be disabled")
    require(re.search(r"usesCleartextTraffic[^\n]*\(type 0x12\)0x0", manifest), "cleartext flag should be disabled")
    cert = run(tools / "apksigner", "verify", "--verbose", "--print-certs", apk)
    require(re.search(r"Verified using v[23] scheme [^\n]*: true", cert), "no modern APK signature")
    require(re.search(r"Number of signers: 1(?:\n|$)", cert), "unexpected signers")
    fingerprint = re.search(r"Signer #1 certificate SHA-256 digest: ([a-f0-9]+)", cert).group(1)
    run(tools / "zipalign", "-c", "-P", "16", "4", apk)
    with zipfile.ZipFile(apk) as archive, tempfile.TemporaryDirectory() as temp:
        names = archive.namelist()
        require(len(names) == len(set(names)) and archive.testzip() is None, "duplicate/damaged ZIP entry")
        require("AndroidManifest.xml" in names, "missing manifest")
        dex_entries = [n for n in names if n.endswith(".dex")]
        require(dex_entries == ["classes.dex"], "unexpected DEX count")
        libs = [n for n in names if n.endswith(".so")]
        require(libs and all(n.startswith("lib/arm64-v8a/") and len(PurePosixPath(n).parts)==3 for n in libs), "unexpected ABI layout")
        for n in names:
            require(not n.startswith("/") and ".." not in PurePosixPath(n).parts and "\\" not in n, "unsafe ZIP entry")
            if n.endswith("/") or n in ["AndroidManifest.xml", "classes.dex", "resources.arsc"] or n in libs: continue
            # No game/music/models, executable plugins, remote URLs, credentials or other assets.
            if re.fullmatch(r"META-INF/(?:MANIFEST.MF|[A-Za-z0-9_-]+\.(?:SF|RSA|EC|DSA))", n): continue
            if n in {"assets/license/"+v for v in ("upstream-MIT.txt","THIRD_PARTY_NOTICES.md","LICENSE-OpenCore-Apache-2.0","PROVENANCE.md","Rust-COPYRIGHT-library.html","Rust-LICENSE-MIT","Rust-LICENSE-APACHE")}:
                data = archive.read(n)
                require(len(data) <= 320000 and b"\x00" not in data, "unexpected notice")
                data.decode("utf-8"); continue
            raise ValueError(f"unexpected APK entry {n}; review before delivery")
        dex = archive.read("classes.dex")
        require(re.fullmatch(rb"dex\n0[0-9]{2}\x00", dex[:8]), "invalid DEX magic")
        require(struct.unpack_from("<I",dex,32)[0] == len(dex), "DEX size")
        require(struct.unpack_from("<I",dex,8)[0] == zlib.adler32(dex[12:]) & 0xffffffff, "DEX checksum")
        require(hashlib.sha1(dex[32:]).digest()==dex[12:32], "DEX signature")
        require(b"Lcom/wenjinglabs/opencorebench/adaptive/MainActivity;" in dex and b"nativeRun" in dex, "missing expected class/native entry in DEX")
        for helper in ("UpdateClient","UpdateFileProvider","ReportClient"):
            require(("Lcom/wenjinglabs/opencorebench/adaptive/"+helper+";").encode() in dex, "missing packaged helper: "+helper)
        symbol_found=False; elf_reports=[]
        for i, n in enumerate(libs):
            data=archive.read(n); so=Path(temp)/f"so{i}"; so.write_bytes(data)
            require(b"invalid_case_mask" in data and b"invalid_operation_multiplier" in data and b"operation_multiplier" in data,"missing bounded config native markers")
            require(b"monotone-ring-reentry-v2" in data, f"stale/absent adaptive candidate tag: {n}")
            require(b"97dd36553a67cbd7af3038603464f7725b9efaa0" in data and b"740940f2d591f8ebcc797710720d3df1b396a8a3" in data, "A/B pin markers absent")
            require(archive.getinfo(n).compress_type==zipfile.ZIP_STORED, "native library unexpectedly compressed")
            require(data[:7]==b"\x7fELF\x02\x01\x01", f"ELF ident: {n}")
            require(struct.unpack_from("<HH", data, 16)==(3,183),f"not AArch64 DSO: {n}")
            phoff=struct.unpack_from("<Q",data,32)[0]; entsize,count=struct.unpack_from("<HH",data,54)
            alignments=[]
            for j in range(count):
                ph=struct.unpack_from("<IIQQQQQQ", data, phoff+j*entsize)
                typ,flags,off,vaddr,_,filesz,memsz,align=ph
                if typ!=1: continue
                require(align >= 16384 and not (align & (align-1)) and (off-vaddr)%align==0, f"PT_LOAD not 16KiB-aligned: {n}")
                require(not ((flags & 1) and (flags & 2)), "RWX LOAD")
                require(off+filesz<=len(data) and filesz <= memsz, "invalid segment")
                alignments.append(align)
            require(alignments,"missing LOAD")
            syms=run("readelf","--dyn-syms","--wide",so)
            symbol_found |= bool(re.search(rf"GLOBAL\s+DEFAULT\s+\d+\s+{JNI}(?:\s|$)",syms))
            exported=set(re.findall(r"GLOBAL\s+DEFAULT\s+\d+\s+(\S+)",syms))
            require(exported=={JNI},f"unexpected public symbol: {exported}")
            needed=re.findall(r"\(NEEDED\).*\[(.*?)\]",run("readelf","-d",so))
            require(set(needed)<=({"libc.so","libdl.so","libm.so","liblog.so","libandroid.so"}|{PurePosixPath(n).name for n in libs}), f"unpackaged library: {needed}")
            elf_reports.append({"name":n,"load_alignments":alignments,"needed":needed})
        require(symbol_found, "nativeRun missing from ARM64 dynamic symbols")
        return {"apk_sha256":hashlib.sha256(apk.read_bytes()).hexdigest(), "signer_sha256":fingerprint, "app_id":PKG,"min_sdk":26,"target_sdk":35,"permissions":sorted(permitted),"dex":dex_entries,"native":elf_reports,"entries":names, "modern_signature":True,"zipalign16K":True}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__); p.add_argument("apk",type=Path); p.add_argument("--build-tools",type=Path,required=True)
    args=p.parse_args();print(json.dumps(audit(args.apk,args.build_tools),indent=2,ensure_ascii=False))
