#!/usr/bin/env python3
"""Fail closed on wrong ABI/PIE/interpreter, malformed segments or <16KiB PT_LOAD alignment."""
import pathlib,struct,sys,hashlib
if not __debug__: raise SystemExit("ELF validation requires Python assertions")
f=pathlib.Path(sys.argv[1]);b=f.read_bytes()
assert len(b)>=64 and b[:7]==b'\x7fELF\x02\x01\x01','not little-endian ELF64'
typ,mach=struct.unpack_from('<HH',b,16)
assert typ==3 and mach==183,'not AArch64 ET_DYN executable (PIE)'
off=struct.unpack_from('<Q',b,32)[0]; ents,n=struct.unpack_from('<HH',b,54)
assert ents==56 and n>0 and off+n*ents<=len(b),'bad program header table'
loads=[];interp=None;dynamic=0;entry=struct.unpack_from('<Q',b,24)[0];entry_ok=False
assert entry>0,'empty executable entry point'
for i in range(n):
    t,flags,fo,va,pa,fs,ms,al=struct.unpack_from('<IIQQQQQQ',b,off+i*ents)
    assert fo+fs<=len(b),'segment outside file'
    if t==1:
        assert fs<=ms and al>=16384 and al&(al-1)==0 and (va-fo)%al==0,'bad PT_LOAD alignment'
        assert flags&3!=3,'writable executable load segment'
        assert va+ms<=1<<64,'address range overflow'
        if flags&5==5 and va<=entry<va+fs: entry_ok=True
        loads.append(hex(al))
    elif t==2:
        dynamic+=1;assert fs>0
    elif t==3:
        assert interp is None
        interp=b[fo:fo+fs]
assert entry_ok and dynamic==1,'missing dynamic executable entry point'
assert loads and interp==b'/system/bin/linker64\0','missing or unexpected Android interpreter'
print(f'{f.name} AArch64 PIE Android ELF; interpreter=/system/bin/linker64; PT_LOAD align={loads}; sha256={hashlib.sha256(b).hexdigest()}; bytes={len(b)}')
