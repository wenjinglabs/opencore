#!/usr/bin/env python3
"""Generate temporary observer save-test source from exact approved Bank."""
import argparse,hashlib
from pathlib import Path
ROOT=Path(__file__).resolve().parent
PIN="c0244ffa5bdca8da4a9d6cce362f79829657e3d36f8fffdb5bf092ed5314da5f"
CRC_PIN="a8fc41c4abd0a070a0b1042935b07a4c41791e0210ee5be7c86d446e3315acf9"
def main():
    p=argparse.ArgumentParser();p.add_argument("out",type=Path);a=p.parse_args()
    code=(ROOT/"../observer-reference/observer.rs").read_bytes()
    if hashlib.sha256(code).hexdigest()!=PIN:raise SystemExit("source pin mismatch")
    crc=(ROOT/"../cold-section-codec/crc.rs").read_bytes()
    if hashlib.sha256(crc).hexdigest()!=CRC_PIN:raise SystemExit("CRC source pin mismatch")
    crc_out=a.out.parent/"snapshot_crc.rs"
    if a.out.exists()or crc_out.exists():raise SystemExit("outputs must be absent")
    crc_out.write_bytes(crc)
    a.out.write_bytes(code+b"\n"+(ROOT/"extension.rs").read_bytes())
if __name__=="__main__":main()
