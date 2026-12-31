# Read-only local controller on the actual bounded 3D section owner

This isolated experiment adapts the already validated generic original voxel
controller to the frozen actual MCC1 3D payload owner. It is not a Minecraft
client, not the packaged one-layer roaming scene, and not a renderer,
persistence, or automatic load/shift implementation.

- Constructor borrows the immutable committed owner for the entire walk.
  The current frame is derived once from its bounded keys. Local coordinates
  use the minimum corner (integer origin), with extents at most 112 × 128 ×
  112 blocks. Only local coordinates enter the original f32 controller; exact
  global cell addressing uses integer addition and global display position
  uses f64. Existing owner validates legal section bounds.
- Explicit registry canonical names classify seven original opaque cubes and
  one original air, never infer air from numeric zero. Every other code,
  absent cell and outside cell is a collision and ray barrier. World walls
  keep the full player body inside the loaded span. No implicit spawn,
  unsupported geometry approximation or automatic placement/removal.
- Read-only Walker exposes look/move/jump and projection, not a mutable Game
  or owner. The borrowed owner cannot change committed frame mid-step.
  Window movement/rebase and scene replacement are left to a separately
  reviewed transaction, not inferred by this module.

## Reproduce

`RUSTC=/path/to/rustc ./run.sh` verifies source pins, generates a temporary
exact 3D owner, and compiles the same prior shared controller. The test creates
actual MCC1 payloads using the owner's codec, an independent procedural cell
oracle, and a separate implementation of the controller bounds. It compares
all 340,000 cells (including outer barriers), exact 24,000 six-component
pose/velocity/projection traces and 3,923 steps with feet above the Y=16
seam over four signed and extreme coordinate sets. Invalid occupied/nonfinite
poses are rejected; no owner epoch or staged count changes. This is host
correctness only, not performance or actual phone behavior.

Independent portable proof: `RUSTC=/path/to/rustc ./run-independent.sh`
also verifies exact mesh and owner source pins. All 32 shapes, 256
six-neighbor mesh builds × 3 paths, 3,948,924 ordered vertices per path,
131,072 independently classified signed cells, 6,144 clamped/nonfinite/
raw-zero barrier steps, 416 hostile poses and coordinates, and 32
staged far-window shifts with no precommit visibility. ARM64 object
compilation passed. The existing diagnostic mesh anchor is center X/Z
and minimum Y, whereas this controller uses minimum X/Y/Z. They must
not be paired until an explicit matching-anchor integration is proven.
