# Experimental per-draw diagnostic VBO bind hoist

Source-only, no production default, APK or quality/renderer-policy change.
Current exact .25 selected single original Rust engine's separate
D224/F256 JNI routes use float24 cache and float24 diagnostic; prior
RO3D, owner/epoch/proof/selection, inventory/durable and shared authority
remain untouched. Actual final Core source331 is validated by expected
byte/mode manifests. Only one generated diagnostic.rs leaf in each
isolated D224/F256 route changes (same patch, SHA df9334d2…). Original
diagnostic SHA f14dcf81…, all frozen source unchanged.

Forward-only actual selected .25 F256 Mesa pbuffer GL-call trace (20
draws, 10 each on cache profile0 and diagnostic profile1) independently
compares RGBA8+D24 and real accepted explicit pbuffer swaps for equal
profile sequences, including cold, stationary, aim/craft, paid edit,
signed far/return. It is instrumentation, not timing or GPU utilization.
Cache steady hits already perform zero upload/ARRAY_BUFFER bind. Actual
paid edit rebuilds four sections (278,640 uploaded bytes). Diagnostic
18 nonempty draws per frame, each uploads all float bytes (~875–880KB)
and repeatedly binds the identical ARRAY_BUFFER VBO 18 times, 17
redundant same-buffer binds **within one synchronous draw**. Zero
equal-size consecutive same-VBO uploads in all ten diagnostic traces:
no basis for same-size glBufferSubData experiment here. Keep exact
glBufferData, STATIC_DRAW, upload size/copy and GL error completion checks.

Narrow candidate: lazily bind that diagnostic VBO on first nonempty
section of each checked synchronous draw; subsequent sections use the
same binding. Local bool only, no retained cross-frame state, no memory
representation/quality/geometry/draw order/budget or renderer-selection
change. If no sections draw, exact old empty clear branch still binds
and clears old VBO. Failure check after each upload remains exact. No
scope beyond that checked thread/current context and actual code without
caller/GL-state-changing callbacks inside the section loop.

Primary reference: [OpenGL ES 3.0.6 specification §2.10.1 and vertex
array buffer association](https://registry.khronos.org/OpenGL/specs/es/3.0/es_spec_3.0.withchanges.pdf)
describes buffer binding and vertex attribute associations. This is a
same-target binding observation under this code's explicit ownership,
not a general cross-frame GL state-cache permission or a claim about
Adreno/Mali physical driver costs. No physical mobile GPU/FPS/memory/
power conclusion from Mesa llvmpipe.

Actual candidate host/ARM builds currently in progress. Exact candidate
call trace, full fault/authority/pixel tests, paired CPU/wall/tails and
ARM64 compile proof pending. No performance result claimed yet.
