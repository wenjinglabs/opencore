#!/usr/bin/env python3
"""Independent published canonical mapping + Python stdlib SHA-256 oracle."""
import hashlib
import struct

lines=["minecraft:"+x for x in ("air","cave_air","void_air","stone","dirt","sand","emerald_block")]
lines+=["minecraft:grass_block\tsnowy="+x for x in ("false","true")]
lines+=["minecraft:oak_log\taxis="+x for x in ("x","y","z")]
for distance in range(1,8):
    for persistent in ("false","true"):
        for waterlogged in ("false","true"):
            lines.append(f"minecraft:oak_leaves\tdistance={distance}\tpersistent={persistent}\twaterlogged={waterlogged}")
for face in ("floor","wall","ceiling"):
    for facing in ("north","east","south","west"):
        for power in ("false","true"):
            lines.append(f"minecraft:lever\tface={face}\tfacing={facing}\tpowered={power}")
lines += [f"minecraft:snow\tlayers={i}" for i in range(1,9)]
assert len(lines)==72
lines += [f"minecraft:water\tlevel={i}" for i in range(8)]
for ew,ns in (("side","none"),("none","side")):
    lines += [f"minecraft:redstone_wire\teast={ew}\tnorth={ns}\tpower={i}\tsouth={ns}\twest={ew}" for i in range(16)]
lines += [f"minecraft:redstone_lamp\tlit={x}" for x in ("false","true")]
lines += ["minecraft:redstone_block"]
assert len(lines)==115

def fingerprint(extensions):
    values=list(enumerate(lines))+list(enumerate(sorted(extensions),256))
    h=hashlib.sha256(b"OpenCore-state-registry-v2\0")
    h.update(struct.pack("<I",len(values)))
    for raw,text in values:
        b=text.encode("ascii")
        h.update(struct.pack("<HH",raw,len(b)))
        h.update(b)
    return h.hexdigest()
builtin=fingerprint([])
extension=fingerprint(["m:x\tq=1","m:x\tq=2"])
assert builtin=="e9922a8e06931b7e276fd3fe055e050b01e07068735365e539900f1a97205cf6"
assert extension=="c7c87635594e3d8515d4d47125f997f580f98656a1ccf7b81dfe44e86889bdcd"
print("independent SHA-256 builtins and two-extension manifest fingerprint: PASS",builtin,extension)
