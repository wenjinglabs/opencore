# Joint read-only 3D controller / six-neighbor diagnostic draw

This is a source-only integrated correctness probe, not an APK scene or
a production renderer. It pins the original 3D actual MCC1 owner,
frozen six-neighbor mesh and original generic first-person controller.
The prior controller local frame is relative to the minimum integer
corner; the previous diagnostic used the midpoint X/Z. A matching
minimum-corner anchor is appended only to the generated temporary mesh
module. It validates the previous frame, first key, and every bounded
local offset. No source under either prior module is modified.

`RUSTC=/path/to/rustc ./run.sh` builds fresh pinned sources and performs
real host Mesa GLES3 renders. The independent reference flattens global
cell-derived mesh geometry in the same minimum-anchor basis, and
compares RGBA8 and quantized D24 pixel by pixel. Across 72 actual frames
(1,382,400 pixels per variant), four signed origins including ±30 million
block limits yield identical traces; four observed poses cross the
vertical seam. The deliberately mismatched prior center anchor yields
a different frame. This catches a plausible rendering bug even though
the independent controller and mesh tests alone both passed.

It remains read-only, uses the temporary diagnostic mesh upload for
every draw, and does not implement window transitions, actual storage
or arbitrary Minecraft data. No phone, timing, memory or FPS claims.
