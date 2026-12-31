# One-section reference block-ID projection

This adapter compares the original Rust finite world data structure to exact
ordered block IDs in a private 16³ Minecraft Anvil section. It does not run
Minecraft, download data, import a whole chunk, preserve world coordinates
in the native world, or establish Minecraft gameplay or renderer parity.

Input uses the adjacent Anvil probe's private schema: schema_version=1,
origin=[x,y,z] aligned to 16, dimensions=[16,16,16],
order="x-fastest,z-next,y-last", palette of {id,properties},
states=4096 palette indices, properties_preserved=true. Bounds, exact types
and repeated JSON keys are checked. The private JSON is not rewritten.

| Minecraft ID (minecraft namespace) | Native ID |
|---|---:|
| air, cave_air, void_air | 0 |
| grass_block | 1 |
| dirt | 2 |
| stone | 3 |
| sand | 4 |
| oak_log | 5 |
| oak_leaves | 6 |

Strict import rejects any used unsupported ID and all nonempty used property
maps. An apparently solid unknown block cannot be substituted for stone.
The explicit --allow-id-only flag permits a lossy projection of supported IDs
with properties; it cannot authorize unknown blocks, and the result remains
labeled not gameplay parity. Alternate air IDs, orientations, occlusion,
collision, lighting, textures and behaviors are not preserved.

An independent, bounded aggregate ID classification reports air versus known
non-air cells using only the above names plus emerald_block. It identifies
unknown/unclassified IDs, marking classification incomplete. It does not
write a stand-in native block, assert full-block collision, compare meshes,
or claim exact material similarity.

Compile from the mc-headless directory (sibling to voxel-opt) with installed Rust:

    rustc --edition=2024 -C opt-level=3 rust-adapter/main.rs -o /tmp/mc-section-adapter
    python3 rust-adapter/adapter.py --section /path/to/private-section.json --rust-bin /tmp/mc-section-adapter

Exit 1 denotes strict rejection or invalid input/native mismatch. Only a
supported projection invokes Rust; it maps each ID independently, clears
the finite native world, populates local xyz 0..15, checks the 4,096 cells
and all remaining native cells for air, and verifies save/load byte stability
and all cell values.

## Verification and scope

    rustc --edition=2024 --test -C opt-level=2 -C overflow-checks=yes rust-adapter/main.rs -o /tmp/mc-section-tests
    /tmp/mc-section-tests
    python3 rust-adapter/test_adapter.py /tmp/mc-section-adapter

Eight Rust tests (including existing World tests) and four Python tests passed.
Python constructs its own synthetic private temporary fixture using all supported
IDs and verifies real Rust binary execution. It is not real Minecraft evidence.

The separately controlled real official-server section contained 4,087 air,
8 stone and one emerald block, no properties. Strict material import correctly
rejected emerald, without invoking the native importer. Whitelisted aggregate
classified 4,087 air and 9 non-air without guessing other names.
This is a useful compatibility gap, not a failed parser. The original block
grid/world and logs remain private. No world, raw section, third-party assets,
or executable binary belongs in this source directory.
