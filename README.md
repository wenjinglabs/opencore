<div align="center">

**简体中文** ｜ [English](README.en.md)

# opencore

**面向 Android 的 Apache-2.0 洁净室 Minecraft: Java Edition 启动器核心库**

Rust 引擎 · 极薄 JNI 桥 · 纯 Kotlin API · 可直接接入 Compose

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Android](https://img.shields.io/badge/Android-10%2B%20%28API%2029%29-3ddc84?logo=android&logoColor=white)](#兼容性)
[![ABI](https://img.shields.io/badge/ABI-arm64--v8a%20release-orange)](#兼容性)
[![AAR](https://img.shields.io/badge/AAR-1.71%20MiB-success)](#性能与体积)
[![Tests](https://img.shields.io/badge/tests-90%20passing-brightgreen)](#构建与测试)

</div>

opencore 是一个可复用的启动器**核心库**，而不是启动器 UI。它把繁琐且重型的部分——下载、校验、解压、清单解析、运行库包管理与启动计划编译——全部放在纯 Rust workspace 中实现，再通过很小的 `io.opencore.core` API 暴露给 Android 宿主。你只需要专注于自己的界面，就能在它之上构建完整的 Minecraft: Java Edition 启动器。

```kotlin
val core = OpenCore.create(context)
core.runtimePacks.configureSources("https://your-mirror.example.com/runtime/manifest.json")

core.installer.install(InstallRequest(mcVersion = "1.20.1", loader = ModLoader.Fabric))
    .collect { /* 安装进度 */ }

val handle = core.launch(
    LaunchConfig(
        account = core.auth.offline("Steve"),
        versionId = "fabric-loader-0.20.1-1.20.1",
        renderer = Renderer.MobileGlues,
    )
)
MinecraftSurface(handle) // 来自可选的 :opencore-compose
```

---

## 特性

| 模块 | 说明 |
|---|---|
| **Rust 引擎** | 基于 `tokio` + `reqwest`/`rustls` 的异步多源下载（HTTP/2、Range 续传）、流式 SHA-1/SHA-256/SHA-512 校验、原子 `0444` 落盘，以及带路径穿越与符号链接防护的并行 `.tar.xz`/`.zip`/`.mrpack` 解压。 |
| **Minecraft 与加载器** | 支持原版、Fabric、Forge 1.20.1+ 与 NeoForge 安装；支持 Modrinth `.mrpack` 安装（解析基础游戏 + 加载器、Modrinth CDN 白名单、文件大小/SHA 校验、重装时跳过已有效文件）。 |
| **运行库包** | AAR 不包含 JRE、渲染器或 LWJGL 二进制。JRE 17/21/25、LWJGL 3.3/3.4/3.4.3 + `lwjgl-sdl`、渲染器、OpenAL、SDL3、JNA、`libjsound` 都按需下载到只读 SHA-256 CAS 存储，并带 24 小时 manifest 缓存和 blob 校验缓存。 |
| **渲染器** | 支持 MobileGlues、Krypton GL4ES（NG-GL4ES 0.4.5）、ANGLE、Zink、Turnip，并按 `MobileGlues → GL4ES → ANGLE → Zink → Turnip` 自动回退。 |
| **自定义渲染器** | `Renderer.Custom(id, metadata)` 与运行时 manifest 元数据可声明 OpenGL 库名、环境变量、支持的 ABI、Android API 范围与 LWJGL 版本范围；不兼容的包会在启动前被跳过。 |
| **JVM 优化 Agent** | 可选的内置 `:opencore-optimizer` Java agent（`LaunchConfig.optimizer`），安全应用启动/渲染/线程池调优默认值——关闭 LWJGL 检查、AWT headless、按 CPU 调整 `ForkJoinPool` 并行度——且绝不覆盖宿主显式设置的 `-D` 属性。 |
| **Native 运行时桥** | 洁净室 C11 实现：通过公开 JNI Invocation API 进程内启动 HotSpot（`dlopen libjvm.so → JNI_CreateJavaVM`）、隔离的 Forge/NeoForge processor 进程、EGL ES3 surface 桥、Android 标准 GLFW 3.4 C API 层（`libopencore_glfw.so`）、Minecraft 26.3+ 的洁净室 SDL3 兼容层（`libopencore_sdl.so`）、输入环形缓冲，以及 `NarratorLinux` → Android `TextToSpeech` 兼容层。 |
| **可选模块** | `:opencore-compose`（`MinecraftSurface`）、`:opencore-controls`（触控 + 输入法栏）、`:opencore-optimizer`（Java agent）、`:openbridge` + 动态 dex 模块（显示、传感器、输入/振动、麦克风 PCM、Camera2 JPEG）。 |
| **许可证合规** | Apache-2.0 核心，零 GPL/AGPL/LGPL 源码或 crate。外部运行库二进制单独下载，并保留各自许可证。 |

---

## 兼容性

| 组件 | 支持范围 |
|---|---|
| **Minecraft** | 1.20.1+ · 已在 1.20.1–1.21.8、26.1/26.2 与 26.4.1 上验证（26.4.1 为 x86_64 模拟器）；真实 ARM64 设备验证待做 |
| **Java** | JRE 17 / 21 / 25，根据版本元数据或 Minecraft 版本自动选择 |
| **LWJGL** | 3.3.3 · 3.4.1 · 3.4.3 + `lwjgl-sdl`（Minecraft 26.3+） |
| **加载器** | 原版 · Fabric · Forge 1.20.1+ · NeoForge · Modrinth `.mrpack` |
| **Android** | Android 10+（`minSdk 29`） |
| **ABI** | `arm64-v8a` 发布；本地模拟器开发可选 `x86_64`（`-PopencoreDevX64=true`） |
| **架构** | `arm64-v8a` 发布 AAR 内的 ELF 库均按 16 KB 页对齐 |

---

## 架构

```text
:opencore (Kotlin API 壳，1,314 LOC)
  ├── opencore-ffi (JNI) ───────────────► libopencore.so        (Rust)
  ├── native C11 桥 ─────────────────────► libopencore_bridge.so
  │                                        libopencore_glfw.so
  │                                        libopencore_sdl.so (26.3+)
  │                                        libflite*.so (TTS 别名)
  └── 内置资源 ───────────────────────────► opencore-optimizer.jar

rust/  (18 个 crate 的 workspace)
  download · extract · mojang · loaders · mrpack · instance · launch · java
  overlay · runtime · runtime-packs · processors · install · launch-prepare
  orchestrator-types · orchestrator · engine (facade) · ffi (JNI 边界)

可选 Android 模块
  :opencore-compose · :opencore-controls · :opencore-optimizer
  :openbridge · :openbridge-api · :openbridge-{display,sensors,input,audio,camera}
```

| 目录 | 作用 |
|---|---|
| `rust/` | 可在宿主机测试的纯 Rust workspace；`opencore-engine` 重新导出稳定的引擎 API |
| `native/` | 洁净室 C11 JNI、JVM 启动器、EGL/GLFW、26.3+ SDL3 兼容层、输入与 TTS 桥 |
| `opencore/` | `:opencore` Kotlin API 壳 |
| `opencore-compose/` | 可选 `MinecraftSurface` 组件与挖孔全屏辅助 |
| `opencore-controls/` | 可选屏幕触控与输入法栏 |
| `opencore-optimizer/` | 纯 Java 游戏 JVM 优化 agent |
| `openbridge*/` | 可选动态 Android 能力桥与 mod API |
| `sample/` | 最小端到端示例启动器 |

详细模块图、ADR、依赖关系与未来路线图见 **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** · 公开 API 参考见 **[docs/API.md](docs/API.md)**。

---

## 性能与体积

| 指标 | 数值 |
|---|---|
| `:opencore` release AAR（`arm64-v8a`） | **1.75 MiB**（`1,830,879` 字节） |
| `:opencore` Kotlin 壳 | **1,314** 行（预算 `< 1,500`） |
| Rust 核心测试 | **90** 条全部通过，耗时 `~0.2 s` |
| 36 MB 并发下载峰值堆内存 | **~7.1 MB**（预算 `< 32 MB`） |
| 冷启动扫描 64 个实例 | **~2.9 ms**（预算 `< 50 ms`） |
| 预热后的启动准备（Houdini 模拟器） | **~0.25 s**（原为 `~14.2 s`） |
| 洁净示例 APK（`arm64-v8a`，R8） | **3.12 MB** 未签名；8/8 内置 ELF 16 KB 对齐 |

---

## 验证快照

| 场景 | 结果 |
|---|---|
| MC 1.20.1 Fabric + Sodium Plus / Forge 47.4.32 | MobileGlues 与 Krypton GL4ES 均可到达标题画面并正常渲染 |
| MC 1.21.8 Fabric 0.20.1 / 1.21.1 NeoForge 21.1.268 | MobileGlues / Krypton 均可到达标题画面，声音引擎正常 |
| MC 1.20.2 / 1.20.4 / 26.1 / 26.2 原版 | JRE 17/25 + LWJGL 3.3.3/3.4.1 可到达标题画面 |
| `.mrpack` + 运行库下载 | 从干净运行库目录完整安装并启动 |
| `:openbridge` Fabric mod 集成 | 显示、传感器、输入/振动、麦克风 PCM、Camera2 JPEG 抓拍 |
| MC 26.4.1（`lwjgl-sdl` + LWJGL 3.4.3） | 通过洁净室 `libopencore_sdl.so` 在 x86_64 模拟器到达标题画面（`Sound engine started`、`swap#60`）；真实设备待做 |
| EGL 帧时间统计（可选） | `OPENCORE_EGL_STATS=1` 时每 300 帧输出 avg/p95/min/max/FPS；x86_64 模拟器 1.20.1 Fabric + GL4ES 与 26.1 + MobileGlues 稳态 60 fps 上限 |
| 渲染缩放 `renderScale` | 0.75x → 810×1440 buffer（1080×1920 物理屏）、viewport 810×1440、60 fps；0.5x 540×960 与默认 1.0x 1080×1920 均正常渲染；洁净壳横屏 0.75x → 1440×810 |
| 真实 ARM64 16 KB 页设备 | 待验证 |

arm64 运行时 manifest 已通过 16 KB 对齐静态审计；尚未在真实 16 KB 页设备上跑完整矩阵。

---

## 构建与测试

**环境要求：** Rust 1.97+（含 `aarch64-linux-android` target）、Android NDK 27（`27.0.12077973`）、CMake `3.22.1`、JDK 17/21、Android SDK 37。

```bash
# Rust 检查与测试（宿主机原生运行）
cd rust
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 交叉编译 arm64-v8a（API 29+）的 libopencore.so
cargo ndk -t arm64-v8a -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi
```

```bash
# Purity gate（Kotlin 行数预算、ABI/sdk 检查、许可证审计、fmt/clippy/test）
bash scripts/gate_core_purity.sh

# 构建 sample 与 release AAR
./gradlew :sample:assembleDebug :opencore:assembleRelease
```

本地 `x86_64` 模拟器开发（发布产物仍只保留 `arm64-v8a`）：

```bash
rustup target add x86_64-linux-android
(cd rust && cargo ndk -t arm64-v8a -t x86_64 -P 29 -o ../opencore/src/main/jniLibs build --release -p opencore-ffi)
./gradlew -PopencoreDevX64=true :sample:assembleDebug :opencore:assembleRelease
```

### 运行 sample

在 `local.properties`（已 gitignore）中配置运行时镜像：

```properties
opencore.runtimeManifestUrl=https://your-mirror.example.com/runtime/manifest.json
```

也可以通过 `adb` 启动 sample：

```bash
adb shell am start -n io.opencore.sample/.MainActivity \
  --es auto e2e \
  --es loader forge \
  --es renderer mobileglues \
  --es manifestUrl https://your-mirror.example.com/runtime/manifest.json
```

---

## 运行库许可证

AAR 本身不包含任何 JRE、LWJGL、渲染器或游戏 native 二进制。宿主按需下载的可选运行库保留各自许可证，包括 MobileGlues（LGPL-2.1）、GL4ES/NG-GL4ES（MIT）、ANGLE（BSD-3-Clause）、Mesa/Zink/Turnip（MIT）、SDL3（zlib）、OpenAL/JNA（LGPL）以及 OpenJDK（GPLv2 with Classpath Exception）。LWJGL 3.4.3 运行包内含官方 LWJGL jars（BSD-3-Clause）、SPIRV-Cross（Apache-2.0）与 libffi（MIT）。

## 许可证

[Apache License 2.0](LICENSE)

## 致谢

感谢 Cloudflare, Inc. 通过 [Cloudflare for Startups](https://www.cloudflare.com/startups/) 提供的云服务额度。我们的在线工具也使用 Cloudflare 的网站防护服务。

<a href="https://www.cloudflare.com/startups/"><img src="./docs/assets/cloudflare-web-badge.png" width="160" alt="我们的在线工具网站由 Cloudflare 提供防护"></a>
