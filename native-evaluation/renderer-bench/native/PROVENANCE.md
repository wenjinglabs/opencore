# Offline Android renderer CPU probes
This benchmark includes six MIT upstream text inputs from Starling historical commit
`97dd36553a67cbd7af3038603464f7725b9efaa0`, plus `sides.rs` from the same pin.
Only isolated helpers are compiled; no complete renderer/game, shaders, worlds, graphics, textures, sounds or Minecraft assets are included. See LICENSE-Starling-MIT and THIRD_PARTY_NOTICES.md. OpenCore fixture/test code uses LICENSE-OpenCore-Apache-2.0.
 
Padded::fill: exact extracted upstream baseline and prior inline candidate.
Pinned preparation and probe from OpenCore commit a8b39b9's
`native-evaluation/experiments/mesher-device/padding`.
Baseline mesher.rs Git blob 9c87aecdaed8b44b4f7e5f913294019a64f7a120;
patched mesher.rs blob caeadad09079723b769e2595a7cfe124b92679ec.
The prepare script verifies all six source Git blob identities (including MIT
license and notices) and the exact patched blob. `source-inputs.sha256` additionally
checks the generated input modules.

Sides::runs: exact three-arm harness from OpenCore commit
`74dbd0a5f2db17a71caa740d43a11b62c626ee2b`, under
`native-evaluation/experiments/mesher-followup/sides`, retained at a8b39b9.
A=baseline, B=inline, C=bitset; not later D/adaptive candidate. Sides source SHA256
1415d250ec0fe35fee75de7bd3cae14907a9670088db3fe8710f2192d3a38d39.
The prior prepare.py verifies source Git blob and SHA256 as well as both patch
hashes. Generated harness SHA256 c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf.

`refresh.sh` reproduces the source-only excerpts offline with the seven exact
original files (LICENSE, THIRD_PARTY_NOTICES.md, mesher.rs, chunk.rs, paletted.rs,
storage.rs and sides.rs) and verifies generated module SHA256 values.
`adapt.py` converts the original CLI print/args boundaries into owned JSON
strings, adds strict clock validation and preserves fixture, loop and
algorithm logic. No full upstream mesher, chunk or sides module is stored in
this deliverable. Checked-in module inputs are sufficient to build offline;
no network retrieval is required on a phone.

Compiler: official Rust 1.97.0, Android NDK r27c. `build.sh` uses identical compiler
flags for each timer arm. Runtime is single-thread CPU-only synthetic data;
the Android UI invokes a whole suite from a background thread, not from a GPU
render loop. Rust std notices are bundled by final APK packaging.
