#!/usr/bin/env python3
import argparse,hashlib
from pathlib import Path
ROOT=Path(__file__).resolve().parent
PIN="53d7ea6a14fc7f449e6cdbd551af8c57ebe0f1d736ad32254a26fd6d913d2f27"
p=argparse.ArgumentParser();p.add_argument("out",type=Path);a=p.parse_args()
code=(ROOT/"../window.rs").read_bytes()
if hashlib.sha256(code).hexdigest()!=PIN or a.out.exists():raise SystemExit("pin/output")
a.out.write_bytes(code+b"\n"+(ROOT/"extension.rs").read_bytes())
