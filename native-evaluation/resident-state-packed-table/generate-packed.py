#!/usr/bin/env python3
"""Pure exact transform of pinned mechanically generated static &str table."""
import ast,hashlib,struct,sys
from pathlib import Path
h=Path(__file__).resolve().parent;source=h.parent/'resident-state-layout/builtin-table.rs'
out=Path(sys.argv[1]);out.mkdir(parents=True,exist_ok=True)
raw=source.read_bytes();assert hashlib.sha256(raw).hexdigest()=='16c5ddde81d6b85a6e3fb41479db3f4655b9cd6bee19ff45a53592bd4218b915'
a=[ast.literal_eval(x.strip()[:-1])for x in raw.decode('ascii').splitlines()if x.strip().startswith('"')]
assert len(a)==115
text=bytearray();offsets=[0]
for line in a:
 b=line.encode('ascii')
 assert b and all(x==9 or 32<=x<127 for x in b)
 text.extend(b);offsets.append(len(text))
assert len(text)==6133 and len(offsets)==116 and offsets[-1]<65536
h0=hashlib.sha256(b'OpenCore-state-registry-v2\0'+struct.pack('<I',115))
for i,line in enumerate(a):
 b=bytes(text[offsets[i]:offsets[i+1]]);assert b==line.encode()
 h0.update(struct.pack('<HH',i,len(b)));h0.update(b)
assert h0.hexdigest()=='e9922a8e06931b7e276fd3fe055e050b01e07068735365e539900f1a97205cf6'
(out/'packed-text.txt').write_bytes(text)
s='''// Generated mechanically from pinned exact 115 canonical builtin strings.
// Plain immutable ASCII text and monotone u16 offsets; no pointer table.
// Each exact slice, count, bounds and ASCII invariant checked.
const BUILTIN_TEXT:&str=include_str!("packed-text.txt");
const BUILTIN_OFFSETS:[u16;BUILTIN_COUNT as usize+1]=[
'''
for i in range(0,len(offsets),12):s+='    '+','.join(map(str,offsets[i:i+12]))+',\n'
s+='''];
const _:()={
    assert!(BUILTIN_TEXT.len()==6133);
    assert!(BUILTIN_OFFSETS[0]==0);
    assert!(BUILTIN_OFFSETS[BUILTIN_COUNT as usize]as usize==BUILTIN_TEXT.len());
    let mut i=0;
    while i<BUILTIN_COUNT as usize{
        assert!(BUILTIN_OFFSETS[i]<BUILTIN_OFFSETS[i+1]);
        i+=1;
    }
    let b=BUILTIN_TEXT.as_bytes();i=0;
    while i<b.len(){assert!(b[i]<128);i+=1;}
};
#[inline]fn builtin_canonical(raw:u16)->Option<&'static str>{
    let i=usize::from(raw);
    if i>=usize::from(BUILTIN_COUNT){return None}
    // Exact checked str slicing; every offset is monotone, total end
    // and ASCII boundaries proven above. No unchecked UTF-8 conversion.
    BUILTIN_TEXT.get(usize::from(BUILTIN_OFFSETS[i])..usize::from(BUILTIN_OFFSETS[i+1]))
}
'''
(out/'packed-offsets.rs').write_text(s)
print(f'PASS exact115/6133 bytes and116 checked u16 offsets, independent fingerprint {h0.hexdigest()}')
for f in ('packed-text.txt','packed-offsets.rs'):print(f,hashlib.sha256((out/f).read_bytes()).hexdigest())
