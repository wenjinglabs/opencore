# :opencore

Android Kotlin thin shell (`< 1,500` LOC) for `opencore`, binding the Rust core engine (`libopencore.so` from `rust/opencore-engine` + `rust/opencore-ffi`) and the clean-room native runtime bridge (`native/`).

## Module Discipline (enforced by `scripts/gate_core_purity.sh`)

- **Rust-first**: All downloads, hashing, extraction, manifest parsing, CAS runtime pack management, and `LaunchPlan` compilation live in `rust/opencore-engine`.
- **Zero heavy JVM/Android dependencies**: No OkHttp, Ktor, Room, KSP, Gson, or Apache Commons.
- **Zero Android UI dependencies**: No Activity, Toast, or Compose (including `androidx.compose.runtime`); `MinecraftSurface` lives in the optional `:opencore-compose` module.
- **Zero bundled runtime binaries**: Release AAR stays `< 5 MB`; JRE, official LWJGL jars + clean-room GLFW layer, renderers, and audio libraries are downloaded on demand into a read-only CAS store.
- **Apache-2.0 clean-room core**: Zero GPL / AGPL / LGPL source code or copyleft-only crates in the library; optional external runtime packs are downloaded separately and retain their own licenses.
- **Modern baseline only**: `arm64-v8a`, `minSdk 29`, Minecraft `1.20.1+`.

See [docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) for the full architecture and local verification commands.
