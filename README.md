<div align="center">

**简体中文** ｜ [English](README.en.md)

# opencore

**面向 Android 的 Apache-2.0 洁净室 Minecraft: Java Edition 启动器核心库**

Rust 引擎 · 极薄 JNI 桥 · 纯 Kotlin API · 可直接接入 Compose

[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Android](https://img.shields.io/badge/Android-10%2B%20%28API%2029%29-3ddc84?logo=android&logoColor=white)](#兼容性)
[![ABI](https://img.shields.io/badge/ABI-arm64--v8a%20release-orange)](#兼容性)
[![AAR](https://img.shields.io/badge/AAR%20%28x86__64%29-2.39%20MiB-success)](#性能与体积)
[![Tests](https://img.shields.io/badge/tests-177%20passing-brightgreen)](#构建与测试)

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
// 可选。按当前分辨率请求最高刷新率，系统决定实际生效的模式。
// MinecraftSurface(handle, preferHighRefreshRate = true)
```

启动时，Core 会预检 Java、游戏文件和模组。能校验来源、大小和摘要的基础文件可自动恢复。模组冲突只提示，保留玩家的模组、配置和存档。宿主可用 [GameHealth](docs/API.md#game-health) 单独检查，或在游戏进程异常退出后读取本地日志诊断原因。

---

## Android 启动器实测

### 同一整合包，三款启动器

在 2 GB 的 x86_64 模拟器上，接入 OpenCore 的 OpenLauncher 比 FCL 早 **11.82 秒**进入同一存档。转动视角时，两者分别为 **206.8 和 173.8 FPS**，P95 帧耗时同为 8.33 ms。OpenLauncher 的应用总内存中位数低 **216.5 MiB**。

![OpenLauncher 和 FCL 进入了世界，Zalith 在启动阶段因低内存被 Android 终止](docs/benchmarks/modpack.zh.svg)

Android 因内存不足终止 Zalith 时，游戏仍在启动。FCL 也被系统因低内存终止，但当时已完成采样、保存世界并返回标题页。每款只测一轮，OpenLauncher 沿用此前同场景记录。宿主机负载、渲染库版本和呈现图层有差异。[每轮数据与测试条件](docs/benchmarks/README.md#launcher-game) · [采样记录](docs/benchmarks/game-launchers-x64.json)

### 安装包与首次打开

OpenCore 让宿主按游戏版本下载所需的 Java 和渲染库。以接入 OpenCore 的 **OpenLauncher** 为例，x86_64 调试版 APK 为 **14.04 MiB**，比 [FCL 1.3.5.4](https://github.com/FCL-Team/FoldCraftLauncher/releases/tag/1.3.5.4) 小 **91.5%**，比 [Zalith Launcher 2.9.3](https://github.com/ZalithLauncher/ZalithLauncher2/releases/tag/2.9.3) 小 **92.2%**。后两款正式版预装了 Java 8、17、21 和 25。例如，只玩需要 Java 21 的版本时，OpenLauncher 只下载 Java 21，无需下载其余三套 Java。首次进游戏仍需下载运行库。

![三款 x86_64 启动器的安装包大小、首次打开到首帧的时间和首屏内存占用对比](docs/benchmarks/first-open.zh.svg)

Zalith 的首帧最快，协议页内存占用最低。三款应用打开后显示的页面不同，首屏数据仅反映启动器本身。另见 [OpenLauncher 新旧版本对比](#pack-benchmark)。

[每轮结果和测试方法](docs/benchmarks/README.md#first-open) · [原始数据](docs/benchmarks/android-x64.json)

---

## 特性

| 模块 | 说明 |
|---|---|
| **Rust 引擎** | 基于 `tokio` + `reqwest`/`rustls` 的异步多源下载（HTTP/2、Range 续传、长队列按吞吐量调整并发、8 MiB 起单文件自适应 1–4 路分段下载）、流式 SHA-1/SHA-256/SHA-512 校验、原子 `0444` 落盘，以及带路径穿越与符号链接防护的并行 `.tar.xz`/`.zip`/`.mrpack` 解压。 |
| **Minecraft 与加载器** | 支持原版、Fabric、Forge 1.20.1+ 与 NeoForge 安装；支持 Modrinth `.mrpack` 安装（解析基础游戏 + 加载器、Modrinth CDN 白名单、文件大小/SHA 校验、重装时跳过已有效文件）。 |
| **模组配置** | [`ModConfigs`](docs/API.md#mod-settings-and-publisher-presets) 提供 JSON、常见 JSON5、TOML 和简单 properties 配置的读写。作者可导出选定字段，接入方可预览并合并商店下发的版本化预设，默认保留玩家修改。 |
| **服务商与密钥** | [宿主策略](docs/API.md#trusted-text-fields-and-provider-profiles) 可限定文本长度和允许的服务商、模型及 HTTPS 地址组合。`ModProvider` 按玩家、实例和配置隔离密钥，商店预设不携带密钥。 |
| **运行库包** | AAR 不包含 JRE、渲染器或 LWJGL 二进制。JRE 17/21/25、LWJGL 3.3/3.4/3.4.3 + `lwjgl-sdl`、渲染器、OpenAL、SDL3、JNA、`libjsound` 都按需下载到只读 SHA-256 CAS 存储，并带 24 小时 manifest 缓存和 blob 校验缓存。 |
| **渲染器** | 支持 MobileGlues、Krypton GL4ES（NG-GL4ES 0.4.5）、ANGLE、Zink、Turnip，并按 `MobileGlues → GL4ES → ANGLE → Zink → Turnip` 自动回退。 |
| **自定义渲染器** | `Renderer.Custom(id, metadata)` 与运行时 manifest 元数据可声明 OpenGL 库名、环境变量、支持的 ABI、Android API 范围与 LWJGL 版本范围；不兼容的包会在启动前被跳过。 |
| **JVM 优化 Agent** | 可选的内置 `:opencore-optimizer` Java agent（`LaunchConfig.optimizer`），安全应用启动/渲染/线程池调优默认值——关闭 LWJGL 检查、AWT headless、按 CPU 调整 `ForkJoinPool` 并行度——且绝不覆盖宿主显式设置的 `-D` 属性。 |
| **启动性能分析** | 可选的[启动分析器](docs/API.md#startup-profiler)分开记录 Fabric 入口、Mixin 转换和线程采样。[查看 152 模组的耗时分布](docs/benchmarks/startup-profile.md)。 |
| **Native 运行时桥** | 洁净室 C11 实现：通过公开 JNI Invocation API 进程内启动 HotSpot（`dlopen libjvm.so → JNI_CreateJavaVM`）、隔离的 Forge/NeoForge processor 进程、EGL ES3 surface 桥、Android 标准 GLFW 3.4 C API 层（`libopencore_glfw.so`）、Minecraft 26.3+ 的洁净室 SDL3 兼容层（`libopencore_sdl.so`）、输入环形缓冲，以及 `NarratorLinux` → Android `TextToSpeech` 兼容层。 |
| **游戏内调节** | [`GameControl`](docs/API.md#game-feedback-and-adaptive-rendering) 回传帧耗时、堆占用和策略回执，按负载调整后台区块重建、透明排序、环境特效与阴影。首版适配 x86_64、Minecraft 1.21.8、Fabric Loader 0.16.14。 |
| **可选模块** | `:opencore-compose`（`MinecraftSurface`）、`:opencore-controls`（触控 + 输入法栏）、`:opencore-optimizer`（Java agent）、`:openbridge` + 动态 dex 模块（显示、传感器、输入/振动、麦克风 PCM、Camera2 JPEG）。 |
| **依赖审查** | 核心采用 Apache-2.0。门禁核对 Cargo 锁定依赖的许可证表达式和随包声明，宿主单独选择运行库。 |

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
:opencore (Kotlin API 壳，1,499 LOC)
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
  :openbridge · :openbridge-api · :openbridge-game · :openbridge-{display,sensors,input,audio,camera}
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

## 启动进度

通过 `handle.startup` 观察当前启动阶段。Compose 可直接使用 `GameLoadingProgress(handle)`。可展开查看模组名、类名、资源标识和耗时。上层可独立订阅 `startupSession.tasks`，控制采样频率、卡顿提醒、历史估时和快照保存。[接入示例](docs/API.md#startup-progress) · [上层控制接口](docs/API.md#host-controls) · [152 模组实测](docs/benchmarks/startup-details-x64.json)

Fabric 实例默认按游戏版本自动下载并缓存 Yarn 类名，保留运行时 ID。可切换为仅缓存、刷新或关闭。[接口与离线策略](docs/API.md#automatic-class-names)

[152 模组 x86_64 单次对照](docs/benchmarks/fabric-cache-x64.json)中，点击到进入同一存档首次从 26.89 秒降到 22.63 秒，重启后从 22.44 秒降到 21.54 秒。新版在安装阶段单独花了 4.33 秒重映射。计入这段准备时间，首次总耗时基本持平。每种情况只测了一次。

## 性能与体积

| 指标 | 数值 |
|---|---|
| `:opencore` 单架构测试 AAR（`x86_64`） | **2.39 MiB**（`2,509,556` 字节） |
| `:opencore` Kotlin 壳 | **1,499** 行（预算 `< 1,500`） |
| Rust 核心测试 | **177** 条通过，另有 2 条手动性能测试 |
| 36 MB 并发下载峰值堆内存 | **~7.1 MB**（预算 `< 32 MB`） |
| 冷启动扫描 64 个实例 | **~2.9 ms**（预算 `< 50 ms`） |
| 预热后的启动准备（Houdini 模拟器） | **~0.25 s**（原为 `~14.2 s`） |
| 示例 APK（`arm64-v8a`，默认未启用 R8） | **28.23 MB** 未签名，11/11 内置 ELF 16 KB 对齐 |

---

<a id="pack-benchmark"></a>

### OpenLauncher 实测 152 模组整合包

![仅比较 OpenLauncher 新旧版本，转视角从 110.0 提升到 206.8 FPS，游戏进程内存从 1023.5 降至 1000.9 MiB](docs/benchmarks/game.zh.svg)

在 [The Vanilla Experience 7.28](https://modrinth.com/modpack/the-vanilla-experience/version/s0dIxtYD) 中，新版自动选择 Krypton GL4ES，同时调整了 Java 堆策略。转动视角时，P95 帧耗时从 **16.67 ms 降到 8.33 ms**。启动器和游戏的合计峰值内存变化很小，从 1,133.6 降至 1,131.7 MiB。新旧版在同一台 x86_64 模拟器各跑一轮。[测试条件与局限](docs/benchmarks/README.md#in-game)

---

## 验证快照

| 场景 | 结果 |
|---|---|
| MC 1.20.1 Fabric + Sodium Plus / Forge 47.4.32 | MobileGlues 与 Krypton GL4ES 均可到达标题画面并正常渲染 |
| MC 1.21.8 Fabric 0.20.1 / 1.21.1 NeoForge 21.1.268 | MobileGlues / Krypton 均可到达标题画面，声音引擎正常 |
| MC 1.20.2 / 1.20.4 / 26.1 / 26.2 原版 | JRE 17/25 + LWJGL 3.3.3/3.4.1 可到达标题画面 |
| `.mrpack` + 运行库下载 | 从干净运行库目录完整安装并启动 |
| [游戏内调节（152 模组，x86_64）](docs/benchmarks/README.md#adaptive-x64) | 各跑一轮。进世界 37.21 → 35.93 秒，转视角 1% Low 90.00 → 93.41 FPS，平均 219.59 → 217.89 FPS，合计内存中位数增加 21.1 MiB。最后一段降低了部分特效。 |
| 模组配置（x86_64，152 模组包的配置快照） | 102 个文件共 473 项全部改值，在另一实例应用后与作者文件逐字节相同。重复应用零改动，恢复原值通过。 |
| Forge 1.20.1 模组配置（Android 16 x86_64 离线） | Verity JE 6.0.0 与 MVBA 1.0.0 的脱敏配置共 3 份。13 项预设改值、重放、恢复和 Android Keystore 密钥隔离通过。未启动游戏或调用 AI。 |
| `:openbridge` Fabric mod 集成 | 显示、传感器、输入/振动、麦克风 PCM、Camera2 JPEG 抓拍 |
| MC 26.4.1（`lwjgl-sdl` + LWJGL 3.4.3） | 通过洁净室 `libopencore_sdl.so` 在 x86_64 模拟器到达标题画面（`Sound engine started`、`swap#60`）；真实设备待做 |
| EGL 帧时间统计（可选） | 使用 `OPENCORE_EGL_STATS=1` 每 300 帧输出 avg/p95/min/max/FPS。用 [SurfaceFlinger 采样脚本](docs/ARCHITECTURE.md#x86_64-performance-checks) 核对高刷新率下的实际呈现帧率 |
| 渲染缩放 `renderScale` | 0.75x → 810×1440 buffer（1080×1920 物理屏）、viewport 810×1440、60 fps；0.5x 540×960 与默认 1.0x 1080×1920 均正常渲染；洁净壳横屏 0.75x → 1440×810 |
| 真实 ARM64 16 KB 页设备 | 待验证 |

arm64 运行时 manifest 已通过 16 KB 对齐静态审计；尚未在真实 16 KB 页设备上跑完整矩阵。

---

## 插件开发

只想给嵩序启动器加一个按钮或检查工具，可以直接下载 [可导入的 JSON 示例](opencore-plugins/src/test/resources/instance-check.json)，在「插件 → 导入 / 上传 → 安装到本机」测试。无需编译启动器。参阅 [插件开发指南与 22 项宿主工具](docs/PLUGIN_DEVELOPMENT.zh-CN.md)。

开发 Android 宿主时，使用 [opencore-plugins](opencore-plugins) 和 [opencore-agent](opencore-agent)。运行 `python3 scripts/publish_android.py` 会构建并检查 7 个本地 Maven 模块。引擎移植、原生代码与旧版游戏适配需要宿主另行实现，详见 [运行引擎接入要求](docs/PLUGIN_DEVELOPMENT.zh-CN.md#engine)。

## 构建与测试

可选的 [Agent 模块](docs/AGENT.md) 支持从上层注册工具、按会话授权、审批和审计，提供 JSON Schema、MCP 工具、模拟实例与离线回放。

运行 `python -B scripts/headless.py` 即可离线检查 Rust、JVM 和 Python 测试，无需启动模拟器或游戏。
加入本地 JAR 验证或 x64 无窗口实测，参见[三级测试与 JSON 报告](docs/HEADLESS.md)。

**环境要求：** Python 3.11+, `cargo-ndk`, Rust 1.97+（含 `aarch64-linux-android` target）、Android NDK 27（`27.0.12077973`）、CMake `3.22.1`、JDK 17/21、Android SDK 37。

```bash
# Rust 检查与测试（宿主机原生运行）
cd rust
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

cd ..
# Gradle 会通过 cargo-ndk 将 Rust 库交叉编译到构建目录。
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
./gradlew -PopencoreDevX64Only=true :sample:assembleDebug :opencore:assembleRelease
```

上面的命令只构建 x86_64。本地双架构构建可用 `-PopencoreDevX64=true`。详见[下载和原生性能验证](docs/ARCHITECTURE.md#x86_64-performance-checks)。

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

AAR 内含 Android 桥、Rust 引擎和优化器，游戏运行库由宿主单独获取。从 Git 工作区运行 Release 构建或 `:opencore:check` 时，会自动执行 `python scripts/audit_licenses.py`，核对锁定依赖的许可信息与 `assets/opencore/THIRD_PARTY_NOTICES.txt`。变更依赖并完成审查后，运行 `python scripts/audit_licenses.py --write` 更新声明。源码标记检查无法证明每一行代码的来源。

运行库可能包含 OpenJDK（GPLv2，标注适用的部分带 Classpath Exception）、MobileGlues（LGPL-2.1）、OpenAL Soft（LGPL）、JNA（Apache-2.0 或 LGPL）、LWJGL（BSD-3-Clause）等。Android 运行包可能修改桌面版 Java 绑定。分发时请逐项核对实际版本的许可文件、源码提供方式及库替换机制。宿主负责配置下载源和本地清单。

## 许可证

[Apache License 2.0](LICENSE)

## 致谢

感谢 Cloudflare, Inc. 通过 [Cloudflare for Startups](https://www.cloudflare.com/startups/) 提供的云服务额度。我们的在线工具也使用 Cloudflare 的网站防护服务。

<a href="https://www.cloudflare.com/startups/"><img src="./docs/assets/cloudflare-web-badge.png" width="160" alt="我们的在线工具网站由 Cloudflare 提供防护"></a>
