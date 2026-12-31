#!/usr/bin/env python3
"""Independent sample canonical-manifest and pack fingerprint (stdlib SHA-256)."""
import contextlib
import hashlib
import io
import runpy
import struct
from pathlib import Path
with contextlib.redirect_stdout(io.StringIO()):
    prior=runpy.run_path(str(Path(__file__).resolve().parents[1]/"state-registry-v2"/"fingerprint_oracle.py"))
ext=["native_demo:amber_tile\tfinish=matte","native_demo:slate_chunk\tgrade=rough"]
registry=prior["fingerprint"](ext)
canonical=(
    "NMOD1\tnative_demo\t1.0.0\n"
    "block\tnative_demo:amber_tile\tstorage_only\n"
    "block\tnative_demo:slate_chunk\tstorage_only\n"
    "state\tnative_demo:amber_tile\tfinish=matte\n"
    "state\tnative_demo:slate_chunk\tgrade=rough\n"
    "item\tnative_demo:amber_tile\t32\tblock_state\tnative_demo:amber_tile\tfinish=matte\n"
    "item\tnative_demo:slate_chunk\t64\tblock_state\tnative_demo:slate_chunk\tgrade=rough\n"
    "recipe\tnative_demo:make_amber_tile\tshapeless\tnative_demo:amber_tile\t1\tnative_demo:slate_chunk=2\n"
).encode("ascii")
h=hashlib.sha256(b"OpenCore-native-modpack-v1\0")
h.update(bytes.fromhex(registry));h.update(struct.pack("<I",1))
h.update(struct.pack("<I",len(canonical)));h.update(canonical)
print(registry,h.hexdigest())
