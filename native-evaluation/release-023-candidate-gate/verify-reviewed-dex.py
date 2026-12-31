#!/usr/bin/env python3
"""Exact final shipped DEX vs independent fully composed source D8 output."""
import argparse,json,os
from pathlib import Path
import gate
APK='7af1a81561bfb30dfe54951ca1c1cb3e3e2df479a70108a608b78abf0ef61467'
DEX='804febbdeab7a1c101c6f8a27c2ab2e73e5347ab63d225e8babe4901ec0c8e5b'
p=argparse.ArgumentParser();p.add_argument('--apk',type=Path,required=True);p.add_argument('--reviewed-dex',type=Path,required=True);a=p.parse_args()
raw,z=gate.old.archive(a.apk,16*1024*1024,1794663,APK);shipped=z.read('classes.dex');reviewed=gate.p.read(a.reviewed_dex,16*1024*1024)
gate.req(len(shipped)==len(reviewed)==670952 and gate.sha(shipped)==gate.sha(reviewed)==DEX and shipped==reviewed,'exact independently composed source D8/shipped bytes')
print(json.dumps({'status':'ok','scope':'actual_signed_apk_dex_exact_independent_reviewed_composed_source_d8','apk_sha256':APK,'dex_sha256':DEX,'dex_bytes':len(shipped),'byte_identical':True,'physical_install_tested':False},indent=2,sort_keys=True))
