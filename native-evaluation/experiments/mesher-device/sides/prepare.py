#!/usr/bin/env python3
"""Create a dependency-free A/B/C/D harness from one locally supplied pinned text file."""
import argparse
import hashlib
import pathlib
import subprocess
import tempfile

ap = argparse.ArgumentParser()
ap.add_argument("sides_rs", type=pathlib.Path)
ap.add_argument("inline_patch", type=pathlib.Path)
ap.add_argument("bitset_patch", type=pathlib.Path)
ap.add_argument("adaptive_patch", type=pathlib.Path)
ap.add_argument("output_rs", type=pathlib.Path)
arg = ap.parse_args()
raw = arg.sides_rs.read_bytes()
assert hashlib.sha256(raw).hexdigest() == "1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39", "wrong sides.rs"
assert hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest() == "42e0954715625405fcb201252fd9b0f1c1a3a147", "wrong Git blob"
here = pathlib.Path(__file__).resolve().parent
def patched(delta, digest):
    assert hashlib.sha256(delta.read_bytes()).hexdigest() == digest, f"wrong patch: {delta.name}"
    with tempfile.TemporaryDirectory() as tmp:
        source = pathlib.Path(tmp) / "crates/horizon-client-render/src/mesher/sides.rs"
        source.parent.mkdir(parents=True)
        source.write_bytes(raw)
        subprocess.run(["git", "apply", "--check", str(delta.resolve())], cwd=tmp, check=True)
        subprocess.run(["git", "apply", str(delta.resolve())], cwd=tmp, check=True)
        return source.read_text()
inline = patched(arg.inline_patch, "1a72af99be79f5541246d2de691a04a08da99be1e187a122d398c42bf5fe6178")
bitset = patched(arg.bitset_patch, "af192f62ef63000142f69484dac0d7198a354dd372472143bbae63e6a897e037")
adaptive_digest = hashlib.sha256(arg.adaptive_patch.read_bytes()).hexdigest()
assert adaptive_digest in {
    "0b99d33ce2d12fc75c3811125fc2acb7b72eb504be6874162680cc9d2c714566",
    "6229d148b7efa46188c9481985bc04ae07f668bfd67e099d40c9a60d2f971ede",
}, "unknown adaptive experiment patch"
adaptive = patched(arg.adaptive_patch, adaptive_digest)
before = raw.decode()
def module(s):
    # Source ranges verbatim, except optional serialization derives stripped.
    s = s[s.index("const BUCKETS:"):s.index("/// Whether meshes sorted from now")] + s[s.index("fn slot("):s.index("/// The bucket of a quad:")]
    assert s.count(", serde::Serialize, serde::Deserialize") == 1
    s = s.replace(", serde::Serialize, serde::Deserialize", "")
    return s + """
pub fn make(e: [u32;14], g: bool, s: bool, p: [f32;7]) -> Sides { Sides{ends:e, grouped:g, split:s, planes:p} }
fn part(p: u8) -> Part { match p { 0 => Part::All, 1 => Part::Opaque, 2 => Part::Cutout, _ => unreachable!() } }
pub fn trace(s: &Sides, mask: u8, p: u8, f: impl FnMut(u32,u32)) { s.runs(|b| mask & (1<<b) != 0, part(p), f); }
pub fn visible(s: &Sides, eye: [f32;3], low: f32, p:u8, f: impl FnMut(u32,u32)) { s.visible_from(eye,low,part(p),f); }
pub fn every(s: &Sides, p:u8, f: impl FnMut(u32,u32)) { s.every(part(p), f); }
"""
arg.output_rs.write_text("#![allow(dead_code)]\n" +
    "".join("mod " + name + " {\n" + module(src) + "}\n" for name, src in [("a", before), ("b", inline), ("c", bitset), ("d", adaptive)]) +
    (here / "bench.rs").read_text())
