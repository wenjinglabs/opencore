# Code included in the isolated phone benchmark
Only the FreeList range allocator and bounded nearest-first helper are excerpted, not the game, renderer, art or other assets.
Upstream: https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0
- crates/horizon-client-render/src/gfx/arena.rs
- crates/horizon-client-render/src/streaming/bounded.rs
Historical MIT license: LICENSE-Starling-MIT (Ludovic Marie and the Horizon contributors).
Candidates apply only the applicable helper hunks from https://github.com/wenjinglabs/opencore/tree/740940f2d591f8ebcc797710720d3df1b396a8a3/native-evaluation/experiments
(arena/freelist/freelist.patch, streaming/topk/topk.patch). The OpenCore repository license is included as LICENSE-OpenCore-Apache-2.0.
Run refresh-slices.py on the two original files and an OpenCore checkout to verify SHA-256 of each parent, patch and fully patched file, and regenerate the four partial modules. No network is needed for the build or for running the app. Both variants use the same compiler flags.
