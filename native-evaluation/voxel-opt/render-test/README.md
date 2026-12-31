# Packed mesh GLES3 correctness smoke

Linux Mesa llvmpipe EGL pbuffer at 160×120; actual GPU API through software
driver, **not mobile hardware throughput, FPS, power, or RSS**.

```sh
rustc --edition=2024 -Awarnings -Copt-level=3 render-test/packed_smoke.rs \
    -Clink-arg=-l:libGLESv2.so.2 -Clink-arg=-l:libEGL.so.1 -o /tmp/packed-smoke
EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true /tmp/packed-smoke
```

The original exposed unit-face renderer and packed greedy mesh renderer use
the same scene and view-projection, depth/cull, clear and color shading.
Compare RGBA output on five independent frames (first person, overhead,
turned camera, interior edit, and chunk seam edit); mask terrain-vs-sky
coverage differences must be exactly zero. The first-person frame produced
two one-pixel boundary attribution differences out of 19,200 (both colors
present as immediate neighbors in both images, no coverage loss). The test
accepts only this narrowly bounded boundary type: at most eight RGB changes
greater than two channel units per frame, each cross-matching an adjacent
pixel in the opposite version, and zero sky coverage change. The other four
frames matched exactly in the observed host run. No blanket pixel parity or
whole-game graphics claim.

Also tests independent per-chunk model revision, changed mesh count and
zero-size upload semantics via the render path, dirty chunk recolor/restoration
with equal unchanged other chunks, and teardown idempotence. The current
renderer uses 4 byte position/material vertices and per-program 42 RGB color
uniforms. Each dirty chunk VBO is separately validated and reuploaded;
unchanged generations avoid upload. The four buffers may retain internal
driver allocation overhead, not measured by this test.
