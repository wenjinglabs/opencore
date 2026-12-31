# 3D greedy rectangles: narrow exact-face experiment, rejected as display default

Primary prior art: [binary greedy meshing v2](https://github.com/cgerikj/binary-greedy-meshing)
uses binary occupancy masks and bitwise face merging; [Laine and Karras,
Efficient Sparse Voxel Octrees](https://research.nvidia.com/publication/2010-02_efficient-sparse-voxel-octrees)
examines compressed hierarchical voxel representations and ray traversal.
[Arm's mobile rendering guidance](https://developer.arm.com/community/arm-community-blogs/b/mobile-graphics-and-gaming-blog/posts/console-quality-game-rendering-on-mobile)
motivates measuring geometry bandwidth. These are research references,
not imported source or borrowed benchmark numbers. A sparse octree ray
renderer is not inherently faster for mutable opaque Minecraft-like cubes.

This experiment is separately generated from the actual pinned 3D MCC1
owner/mesh. It scans each 16×16 face plane, classifies current exact
registry IDs and six current neighbor views, then greedily merges only
adjacent visible unit faces with identical canonical original material and
direction. Unknown/missing faces stay deferred and unsupported center
counts remain exact. Rect descriptor 7 bytes, max 24,576 entries, no new
topology beyond coplanar rectangles; actual expansion to same flat RGB,
explicit winding. This does not model textures, AO, lighting, fluids,
translucency, noncube geometry or actual Minecraft rendering. Same full
signature and fail-closed bounded output. No production change.

Actual host proof builds 85 authored sections; 50,105 exposed unit
faces covered without gaps/duplicates, 41,182 rectangles. For flat
layered world (18 sections) 6,912 unit faces → 27 rectangles, equivalent
float vertex payload 995,328 → 3,888 B; checkerboard has no merges at all,
and sparse/dense mixed cases almost none. Rect descriptor sizes are
arithmetic, not physical memory. There is no throughput benchmark or
claim that the extra plane scan is faster.

Actual Mesa GLES displayed image/depth comparison, 28 frames / 537,600
pixels, three orthographic plus one perspective per case. All geometry
coverage exact, orthographic pixel results exact; perspective produced
3 unequal RGBA pixels and 1,158 unequal quantized D24 pixels across
the corpus (885 depth differences in flat layers). Likely changed
triangle interpolation/rasterization and edge coverage; this is an
inference, not driver proof. The current equality gate requires exact
pixels/depth, so **do not use this as a production default**. Do not
suppress the failures by weakening the comparator. Future physical-device
quality study may evaluate an explicit optional geometric simplification
only if that behavior is intended. Tests retain all diffs and actual
coverage proof. No phone or FPS claim.

Independent review repeated the negative raster result and expanded all
32 supported shapes/256 real sections against a separate expected exposed
face set (3,948,924 corresponding ordered unit vertices); exact material,
normal, winding and color, no gaps/duplicates, cap/malformed refusals.
Thus geometric correctness does not imply exact perspective rasterization.
