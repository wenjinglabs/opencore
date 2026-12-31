# Original Rust voxel preview 0.12.0

The launcher now offers the original VXL1 world and three independent
typed VXS2 creative-world slots. Explicit new or copy-from-committed VXL1
to an empty slot; no implicit migration, overwrite or silent fallback.
Typed play supports the fixed original amber sample as a seventh material,
using the same generic Rust movement/collision/edit controller and the
original GLES3 float renderer. Legacy world remains dormant while a typed
world is active. Typed saves use bounded private-filesDir store, checked
exact-byte CAS, previous backup and explicit save; corrupt/incompatible,
unavailable or unfinished transaction slots remain blocked. Reload is an
explicit action with warning about discarding unsaved edits. No inventory
consumption, Java mod execution, arbitrary package install, generalized
Minecraft survival, imported full-world play or complete modpack support.

The original float mesh also uses the exact direct neighbor-mask,
precomputed original face color and six-vertex bulk path:
[measured study](float-mesh-study/README.md). Ordinary host terrain mesh
rebuild thread CPU −53.85% to −60.08% across three paired runs, identical
retained capacity and vertices. Separate software draw+finish test is
mixed/no reliable end-to-end gain. No whole-game FPS claim.

Private signed APK 729,703 B, SHA-256
`a7e9b5c2c28a5f6e160d87aa70592ab0ccffca15c4f5929b9cf02365342145e7`.
Native lib 621,104 B SHA
`2ee439ec116ce6c4cee3d3b43fb0b4649e2d17e4f485ce17adae04442e795e82`.
Same original public signer digest
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode12, API29+/target35, 22 JNI exports, four aligned ELF 16 KiB
LOAD, ZIP alignment, no permissions, only launcher exported. Native file
growth 99,672 B (+19.12% vs 0.11), not runtime memory.
Source commit `f1cd4db40b6bda8e3ee3220a24759062ebb3be18`.
Private Core ZIP 828,818 B SHA
`2d5e250a40fde4af92bf5c0b17a9d2f670d864fe4fbd06d7909b474c51049e8d`.
It includes two exact native libraries (standalone typed control API is
not a second gameplay engine), original sample, 131 source files and
licenses. Other source prototypes are not necessarily shipped as gameplay.

36 Rust tests, actual Java/JNI/EGL (including simultaneous independent
GL threads, failed-generation handling, two-process durable save/reopen,
CAS conflict, dirty switch rejection, original VXL unchanged), default
and rotating 200,000-step production replay, 32,888 edits/1,584 snapshot
comparisons, all exact. New Java slot gate 29,041 and production UI
contract 7,137 assertions, all previous regression categories pass.
Independent exact signed APK audit passed. Two previous software emulator
boot attempts never installed any APK. No actual physical phone test,
Android lifecycle/power-cut proof, measured phone FPS or mod compatibility.
This is an installable signed original creative preview, not full Minecraft.
