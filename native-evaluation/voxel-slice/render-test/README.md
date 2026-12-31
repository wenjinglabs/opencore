# Renderer host smoke

This validates GLES drawing with a real offscreen EGL pbuffer on Linux. It is
not Android-device measurement or benchmark FPS. The tested driver is Mesa
software renderer llvmpipe, OpenGL ES 3.2.

```sh
rustc --edition=2024 -Copt-level=3 -Cdebuginfo=0 render-test/smoke.rs \
  -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o /tmp/voxel-gles-smoke
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true /tmp/voxel-gles-smoke
```

Checks: sky clear, depth rejects later rear triangle, exact revision controls
GPU uploads, changed vertex count without revision rejected, clockwise winding
culled, empty mesh, actual generated voxel world and first-person projection,
camera yaw/pitch changes framebuffer, explicit/idempotent GL resource destroy.
Renderer shader receives original per-face shaded vertex colors from the Rust
mesher. The Rust renderer allocates a single VAO/VBO/program, repeats no mesh
upload for unchanged revisions, uses a maximum 24MiB explicit vertex buffer
size before driver overhead, and does not issue GL teardown calls on Drop.
The caller must create/destroy handles on their owning current GLES3 context.
On context loss, abandon stale names and recreate. No Vulkan, textures,
game assets, mod compatibility, or physical-phone frame/power metrics.

Additional integrated smoke invokes the actual Rust C ABI, not separate world
or renderer calls. Build host staticlib and link to Linux Mesa EGL/GLES:

```sh
rustc --edition=2024 -Copt-level=3 --crate-name voxelpreview --crate-type staticlib ../native/lib.rs -o /tmp/libvoxelpreview-host.a
cc -O2 integrated.c /tmp/libvoxelpreview-host.a -Wl,-l:libEGL.so.1,-l:libGLESv2.so.2 -lm -ldl -lpthread -o /tmp/voxel-integrated
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 /tmp/voxel-integrated
```

This creates two actual contexts, exercises native surface creation, GL
draw and yaw, save/reject corrupt load, context recreation and world/view
preservation (pixel-exact comparison across the contexts). See integrated.txt.
It is a host software renderer correctness check, not Android performance.
