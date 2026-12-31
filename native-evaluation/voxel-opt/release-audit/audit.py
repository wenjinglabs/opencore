#!/usr/bin/env python3
"""Fail-closed gate for this original offline ARM64 preview's exact APK bytes."""
import argparse
import hashlib
import json
import pathlib
import re
import struct
import subprocess
import xml.etree.ElementTree as ET
import zipfile

PACKAGE = "io.opencore.voxelpreview"
NATIVE = "lib/arm64-v8a/libvoxelpreview.so"
ENTRIES = {"AndroidManifest.xml", "resources.arsc", "classes.dex", NATIVE,
           "assets/license/LICENSE-OpenCore-Apache-2.0",
           "assets/license/Rust-LICENSE-APACHE", "assets/license/Rust-LICENSE-MIT",
           "assets/license/Rust-COPYRIGHT-library.html"}
NEEDED = {"libGLESv3.so", "libEGL.so", "liblog.so", "libdl.so", "libm.so", "libc.so"}
ANDROID = "{http://schemas.android.com/apk/res/android}"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def invoke(*args):
    return subprocess.run([str(a) for a in args], check=True, capture_output=True,
                          text=True, timeout=30).stdout


def parse_tree(raw):
    """AAPT2 text XML tree; ignore namespace header, preserve nesting."""
    roots, stack = [], []
    for line in raw.splitlines():
        line_s = line.lstrip()
        indent = len(line) - len(line_s)
        if line_s.startswith("N: "):
            continue
        if line_s.startswith("E: "):
            while stack and stack[-1][0] >= indent:
                stack.pop()
            node = [line_s[3:].split()[0], {}, []]
            (stack[-1][1][2] if stack else roots).append(node)
            stack.append((indent, node))
        elif line_s.startswith("A: "):
            require(stack and indent > stack[-1][0], "orphan XML attribute")
            match = re.fullmatch(r'([^=]+)=(.*)', line_s[3:])
            require(match, "unexpected XML attribute")
            name = re.sub(r'\(0x[0-9a-fA-F]+\)$', '', match[1])
            name = name.replace("http://schemas.android.com/apk/res/android:", ANDROID)
            value = match[2]
            if value.startswith('"'):
                string = re.match(r'^"([^"]*)"(?: \(Raw: ".*"\))?$', value)
                require(string, "unexpected XML string")
                value = string[1]
            attrs = stack[-1][1][1]
            require(name not in attrs, "duplicate XML attribute")
            attrs[name] = value
        else:
            require(not line_s, "unexpected AAPT2 XML line")
    require(len(roots) == 1 and roots[0][0] == "manifest", "manifest root")
    return roots[0]


def manifest_contract(raw, source):
    root = parse_tree(raw)
    attrs, children = root[1], root[2]
    require(attrs.get("package") == PACKAGE == source.get("package"), "package")
    require(not any(k in attrs for k in (ANDROID+"sharedUserId", ANDROID+"sharedUserMaxSdkVersion",
                                        ANDROID+"sharedUserLabel")), "shared UID")
    for key in ("versionCode", "versionName"):
        require(attrs.get(ANDROID + key) == source.get(ANDROID + key), "version " + key)
    require(sorted(c[0] for c in children) == ["application", "uses-feature", "uses-sdk"],
            "unexpected manifest children (permissions/components)")
    sdk = next(c for c in children if c[0] == "uses-sdk")
    require(sdk[1].get(ANDROID+"minSdkVersion") == "29" and
            sdk[1].get(ANDROID+"targetSdkVersion") == "35", "SDK contract")
    feature = next(c for c in children if c[0] == "uses-feature")
    require(feature[1].get(ANDROID+"glEsVersion") == "0x00030000" and
            feature[1].get(ANDROID+"required") == "true", "GLES3 contract")
    app = next(c for c in children if c[0] == "application")
    for k in ("allowBackup", "usesCleartextTraffic", "debuggable", "testOnly"):
        require(app[1].get(ANDROID+k, "false" if k in ("debuggable","testOnly") else "") == "false", k)
    require(app[1].get(ANDROID+"name") == ".VoxelApplication", "application class")
    activities = app[2]
    require(all(a[0] == "activity" for a in activities), "unexpected application component")
    actual = {a[1].get(ANDROID+"name"): a[1].get(ANDROID+"exported") for a in activities}
    expected = {a.get(ANDROID+"name"): a.get(ANDROID+"exported")
                for a in source.findall("./application/activity")}
    require(len(actual) == len(activities) and actual == expected, "activity mismatch")
    require(actual.get(".LauncherActivity") == "true" and
            all(v == "false" for k,v in actual.items() if k != ".LauncherActivity"),
            "exported component policy")
    for a in activities:
        if a[1].get(ANDROID+"name") == ".LauncherActivity":
            require(len(a[2]) == 1 and a[2][0][0] == "intent-filter", "launcher filter")
            filters = a[2][0][2]
            require(sorted((c[0],c[1].get(ANDROID+"name")) for c in filters) ==
                    [("action","android.intent.action.MAIN"),("category","android.intent.category.LAUNCHER")],
                    "launcher intent")
        else:
            require(not a[2], "internal activity has filter")
    return actual


def zip_contract(path, native_bytes):
    require(path.stat().st_size <= 16*1024*1024, "APK size cap")
    with zipfile.ZipFile(path) as z:
        names = z.namelist()
        require(len(names)==len(set(names)) and set(names)==ENTRIES, "ZIP entry allowlist")
        require(sum(i.file_size for i in z.infolist()) <= 32*1024*1024, "ZIP expansion cap")
        require(z.testzip() is None, "ZIP CRC")
        i = z.getinfo(NATIVE)
        require(i.compress_type == zipfile.ZIP_STORED and z.read(i)==native_bytes,
                "embedded library differs or compressed")
        with path.open("rb") as f:
            f.seek(i.header_offset)
            header = f.read(30)
        require(len(header)==30 and header[:4]==b"PK\x03\x04", "local ZIP header")
        name_len, extra_len = struct.unpack_from("<HH",header,26)
        require((i.header_offset+30+name_len+extra_len)%16384 == 0, "native ZIP data alignment")


def elf_contract(raw, expected):
    require(re.search(r"Class:\s+ELF64\b",raw) and re.search(r"Machine:\s+AArch64\b",raw)
            and re.search(r"Type:\s+DYN\b",raw), "ELF ARM64 DSO")
    loads = [line.split() for line in raw.splitlines() if re.match(r"\s+LOAD\s+",line)]
    require(bool(loads) and all(int(x[-1],16)==16384 and
            int(x[1],16)%16384==int(x[2],16)%16384 and
            not ("W" in ''.join(x[6:-1]) and "E" in ''.join(x[6:-1])) for x in loads),
            "ELF LOAD alignment/WX")
    stacks = [line.split() for line in raw.splitlines() if re.match(r"\s+GNU_STACK\s+",line)]
    require(len(stacks)==1 and "E" not in ''.join(stacks[0][6:-1]), "GNU stack")
    require(not any(x in raw for x in ("TEXTREL", "(RPATH)", "(RUNPATH)")), "text relocations or search path")
    require(set(re.findall(r"Shared library: \[([^\]]+)\]",raw))==NEEDED, "native dependency policy")
    exports = set()
    for line in raw.splitlines():
        row = re.match(r"^\s*\d+:\s+\S+\s+\d+\s+(\S+)\s+(GLOBAL|WEAK|UNIQUE)\s+(\S+)\s+(\S+)\s+(\S+)(?:\s+.*)?$", line)
        if row and row[4] != "UND":
            require(row[1]=="FUNC" and row[2]=="GLOBAL" and row[3]=="DEFAULT" and row[4].isdigit(),
                    "JNI export definition type/visibility")
            exports.add(row[5])
    require(exports==expected, "JNI dynamic exports differ")
    return len(loads),sorted(exports)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--apk",type=pathlib.Path,required=True)
    p.add_argument("--native",type=pathlib.Path,required=True)
    p.add_argument("--tools",type=pathlib.Path,required=True)
    p.add_argument("--signer",required=True)
    p.add_argument("--source",type=pathlib.Path,default=pathlib.Path(__file__).resolve().parent.parent)
    args=p.parse_args()
    require(re.fullmatch(r"[0-9a-fA-F]{64}",args.signer),"signer digest format")
    sdk=args.tools/"sdk/build-tools"
    llvm=args.tools/"sdk/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf"
    require(args.apk.stat().st_size <= 16*1024*1024 and args.native.stat().st_size<=8*1024*1024,
            "input size cap")
    signing=invoke(sdk/"apksigner","verify","--verbose","--print-certs",args.apk)
    require("Number of signers: 1" in signing.splitlines() and
            "Verified using v3 scheme (APK Signature Scheme v3): true" in signing.splitlines()
            and re.findall(r"^Signer #1 certificate SHA-256 digest: (\w+)$",signing,re.M)==[args.signer.lower()],
            "APK signature/certificate")
    invoke(sdk/"zipalign","-c","-P","16","4",args.apk)
    native=args.native.read_bytes()
    zip_contract(args.apk,native)
    source=ET.parse(args.source/"android/AndroidManifest.xml").getroot()
    activities=manifest_contract(invoke(sdk/"aapt2","dump","xmltree","--file","AndroidManifest.xml",args.apk),source)
    permissions=invoke(sdk/"aapt2","dump","permissions",args.apk)
    require(permissions.strip()=="package: "+PACKAGE,"permissions")
    expected=set(re.findall(r"^\s*(Java_\w+);\s*$",(args.source/"native/exports.map").read_text(),re.M))
    require(bool(expected),"empty export map")
    load_count,exports=elf_contract(invoke(llvm,"-h","-l","-d","--dyn-syms",args.native),expected)
    print(json.dumps({"status":"ok","apk_sha256":sha(args.apk.read_bytes()),
        "apk_bytes":args.apk.stat().st_size,"native_sha256":sha(native),"native_bytes":len(native),
        "package":PACKAGE,"version":source.get(ANDROID+"versionName"),"code":int(source.get(ANDROID+"versionCode")),
        "signed_v3_sha256":args.signer.lower(),"permissions":0,"activities":activities,
        "arm64_load_segments":load_count,"jni_exports":exports,"physical_install_tested":False},sort_keys=True,indent=2))


if __name__=="__main__":
    main()
