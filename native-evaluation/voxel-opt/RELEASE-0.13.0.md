# Original Rust voxel preview 0.13.0

Same original single Rust creative engine, launcher, VXL1 legacy and
three typed VXS2 creative slots as 0.12.0. The typed active world now uses
a small per-catalog face-color table with direct guarded dense u16 neighbor
scan and exact ordered mesh bulk append. Original reference loop retained
for unusual output capacity, unsupported or larger future catalog scope.
No change to save codec, material approval, controller, renderer/shader,
legacy mode, JNI APIs, settings or game content.

[Typed mesh study](../typed-mesh-fast/README.md): two pinned x86_64
host affinities, 16 alternating pairs each, terrain rebuild CPU reduced
62.8% and 64.4%; edit + terrain rebuild −65.6%/−69.7%, checker
−30.5%/−35.8%, all nine medians improved. Actual production 512 rebuilt
meshes/52,495,932 vertex bit patterns, exact output capacity, saves and
revisions; independent manual 128 mesh/12,762,384 vertices. Software EGL
80 exact RGBA8 and quantized D24 frames/1,536,000 pixels. Active typed
world object increases by 616 B including immutable face table; no
allocation in default legacy path. Results are typed mesh rebuilding,
not stable frame throughput or physical Android FPS.

Private same-signed APK **733,799 B**, SHA-256
`9e273e64b5097e7ec9f1dca3129ef332b54b041c04b5e8fbf93910703737c92c`.
Native library 623,760 B SHA
`c7303f775b9929e9c90444402afb90a7ce15ca5ee76f4010932189c47718cf2d`
(+2,656 B, 0.43% vs 0.12).
Source `2853bec599fa594d455cfc7e5b703d68fe4a2561` tree
`1ab50a20bbd0a3620a17a5ce3fb22646e8ca9db1`.
Core ZIP 845,843 B SHA
`cd865e6281c193daa36d81a670b9723053039121434f8beb0338980864e193cf`;
142 pinned source files plus exact preview/standalone typed-control
libraries, licenses/header. Standalone C API is not another game engine.

36 Rust and actual host JDK -Xcheck:jni EGL/save/slot/legacy gates,
all 12 existing Java contract groups including 29,041 slot gate and
7,137 production route tests passed. Independent actual APK and Core
ZIP audit: same public signer `d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
versionCode13/0.13.0, API29+/target35, 22 JNI exact, 4×16 KiB
ELF LOAD and aligned native ZIP, zero permissions, only launcher exported.
No physical phone installation/performance test, no full Minecraft or
Java modpack compatibility claim. This is an installable original creative preview.
