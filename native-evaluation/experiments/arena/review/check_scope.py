#!/usr/bin/env python3
"""Fingerprint the two reviewed source texts and demonstrate byte-for-byte scope."""
import difflib, hashlib, sys
from pathlib import Path
if len(sys.argv)!=3:
    raise SystemExit("usage: python3 check_scope.py BASE_ARENA_RS CANDIDATE_ARENA_RS")
def verified(p, digest):
    b=Path(p).read_bytes()
    assert hashlib.sha256(b).hexdigest()==digest, p
    return b.splitlines(keepends=True)
a=verified(sys.argv[1],'347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47')
b=verified(sys.argv[2],'a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0')
segments=[x for x in difflib.SequenceMatcher(None,a,b,autojunk=False).get_opcodes() if x[0]!='equal']
# Zero-based half-open ranges, easy to map back to exact diff.
assert [(x[1],x[2]) for x in segments]==[(416,418),(671,672)],segments
assert sum(line.count(b'self.grow(') for line in a)==1
assert sum(line.count(b'self.grow(') for line in b)==1
print('exact source hashes verified; only old lines 417-418 and 672 replaced; sole grow call retained')
