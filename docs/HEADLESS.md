# OpenCore 无窗口回归测试

在仓库根目录执行。需要 Python 3.11+、JDK 21、Rust、Android SDK 和项目构建环境。Windows 可将 `JAVA_HOME` 指向 JDK 21。Gradle 和 Cargo 默认使用离线模式，首次准备依赖时加 `--online`。Gradle Wrapper 自身、编译工具和 Android SDK 仍需预先安装。

| 层级 | 检查范围 | 是否启动游戏 |
| --- | --- | --- |
| L1 | Rust 工作区、Core、Agent 工具、Compose、优化代理、OpenBridge 的宿主机测试以及 Python 脚本测试 | 否 |
| L2 | 本地模组元数据和入口类、真实客户端 Mixin 注入点、加载器字节码、可选实际 Core 启动健康检查及预热 | 否 |
| L3 | 独立测试 APK、真实 x64 Android JVM、渲染、启动事件、退出与清理 | 是 |

## L1 日常检查

```sh
python -B scripts/headless.py
```

默认只跑 L1。不会调用 ADB。L1 不包含在线映射下载、Android 仪器测试或后台传输性能测试。Gradle 可以复用未变更的测试结果。Rust 报告单独计入忽略项。

## L2 验证本地文件

```sh
python -B scripts/headless.py --levels 1,2 --mods /data/test/mods
python -B scripts/headless.py --levels 2 --libs /data/test/libs --client /data/test/client-intermediary.jar
python -B scripts/headless.py --levels 2 --libs /data/test/libs --loader forge=/data/test/javafmllanguage.jar --loader neoforge=/data/test/fml-loader.jar --loader quilt=/data/test/quilt-loader.jar
```

这些选项可以合并。只执行明确提供的检查。也可传入 `--fixture /data/test/files --instance demo`，从实例下的 `.minecraft` 推导 `mods` 和 `libraries`。服务端、客户端原版 JAR 和中间命名 JAR 不可互换。

- `--mods` 检查顶层 JAR 的 Fabric、Quilt 或 Forge 系列元数据。对 Fabric 和 Quilt 另统计入口声明、同一 JAR 内能找到且带 class 文件头的入口和未解析项。来自嵌套库、外部依赖或自定义适配器的入口可能无法在当前文件找到。未解析数只供排查。没有加载模组代码或模拟完整依赖解析。
- `--client` 对 Minecraft 1.21.8 intermediary 客户端做内存中的 Mixin 转换，核对 8 个类上的 12 处调用，包含启动完成、音效和资源读取。需要 Fabric Loader 0.16.14 和 Sponge Mixin 0.15.5+mixin.0.8.7。
- `--loader` 可重复。Forge 使用 javafmllanguage，NeoForge 使用 FancyModLoader 的 loader，Quilt 使用 quilt-loader。用真实类文件检查构造、事件分派或入口探针及 ASM 数据流，不能证明运行时模块可见性。
- `--libs` 会递归查找 ASM 9.8 的 core、analysis、commons、tree、util 和客户端检查所需的 Fabric 依赖。每个指定文件名只保留一份。请仅使用可信依赖，它们会进入测试 JVM 的类路径。客户端和待检查的加载器只按数据读取。请勿提交游戏、整合包或运行库。

### L2 实际宿主 Core 整合包检查（无需 JVM、Gradle 或模拟器）

`--core-modpack` 通过 Rust 调用实际 `health::inspect()`，而不是 Python
元数据解析器。单独运行这项只需 Python 3.11+ 和可离线编译 Core 的 Rust
工具链/依赖；不需要 JDK、Android SDK、显示服务器或 ADB。

```sh
python -B scripts/headless.py --levels 2 --core-modpack \
  --fixture /data/test/files --instance demo --report /tmp/core-modpack.json
```

- 提供可信、静止的本地已安装测试目录，含 `runtime/` 和
  `instances/demo/{instance.json,launch-profile.json,.minecraft/}`。实例 ID
  必须匹配。默认只读检查，不创建 Downloader、不下载/修复/执行代码；
  检查实际 Core 管理收据、classpath JAR、资源索引、Java 文件存在性、
  模组及依赖提示。默认不会另外执行 L2 Python 模组检查；若需要可显式
  加 `--mods`。未指定 `--core-modpack` 时原有 L2 行为不变。
- 退出码 0 表示没有 Core 阻塞错误（不代表加载器实际接受所有模组）；
  返回的 WARNING 是建议性的。`--core-strict` 也将 WARNING 视为失败。
  `readonly.issue_counts` 仅记录 Core 返回的 level/code 汇总，受已有诊断
  条数上限约束，并非所有问题或实际加载模组数。不保存问题详情、绝对
  路径、账号数据、启动参数或模组定义的 ID。Fabric 依赖图只检查 Core
  能理解的语法，非完整 Fabric Loader 求解；`MOD_SCAN_PARTIAL` 和未知规则
  不能证明兼容。Java 检查只确认文件存在性，不验证 ABI/可执行性。
- **仅在可修改的专用测试副本** 加 `--core-prewarm 3`（0–20 次）。实际
  `health::prewarm()` 允许写入、更新或使已有 `opencore/startup` 和运行库
  校验提示失效；脚本不主动清空缓存或重置实例，也不会下载或修复。即使只读检查失败，显式
  请求仍测量预热；预热不返回诊断、跳过收据哈希，不能替代真正启动检查。
  第一项只是当前缓存状态的第一次观测，已有缓存时可能已命中；之后
  的条目记录 Core 的 `mods_opened/reused`、`jars_checked/reused`、
  `graph_reused` 等。要对比无提示状态，应使用新建的测试副本，不清空
  用户真实缓存。默认先只读检查再预热；使用 `--core-prewarm-first`
  （要求非零预热次数）可先测预热，避免同一进程中的只读检查先扫描模组。
  `--core-release` 使用仓库的 release 优化配置；报告记录 Cargo profile
  和操作顺序。无提示不等于冷磁盘，请分别记录操作系统页面缓存状态。
  目录存在性及直接结构符号链接会被检查，预热还拒绝
  非真实目录的 `opencore/startup`、`runtime/{verify-cache,blobs,extracted}`
  和非普通文件的对应启动提示。但这不是针对恶意归档或并发修改的文件
  系统沙箱。
- `elapsed_ms` 和 `peak_heap_bytes` 是宿主调用内的观测值，包括分配统计
  开销。堆内存值是相对调用开始的最大额外逻辑请求存活堆，不是 RSS 或
  Android PSS，也不含分配器保留或旧/新 realloc 同时存在的临时内存。
  使用 `--core-timing-only` 可关闭分配计数（仍有一次原子开关判断），
  此时 `peak_heap_bytes` 为 `null`，应在另一个等价测试副本测量堆内存。
  Python 外层 `elapsed_ms` 包括首次 Cargo 编译；Cargo 默认离线，
  `--online` 仅允许构建依赖解析（报告 `cargo_offline`），Core 检查本身
  始终不联网。未启动游戏或渲染器，不代表真机 FPS、完整启动耗时或
  游戏/模组启动成功。

也可直接使用独立 Rust 入口，标准输出仅为 JSON 报告：

```sh
cd rust
cargo run --quiet --locked --offline -p opencore-install --example headless_modpack -- \
  --fixture /data/test/files --instance demo
# 专用可修改副本，带预热观测：
cargo run --quiet --locked --offline -p opencore-install --example headless_modpack -- \
  --fixture /data/test/files --instance demo --prewarm 3 --strict
# 仅计时，关闭分配计数：
cargo run --quiet --locked --offline -p opencore-install --example headless_modpack -- \
  --fixture /data/test/files --instance demo --prewarm 3 --timing-only
```

直接入口返回 0（通过 Core 检查）、1（有阻塞问题；JSON 仍可读取）、
2（参数/目录错误）。Python 报告在 `L2.core-modpack` 中保留这项实际
Core 的 JSON 结果。请不要把包含账号、游戏或整合包版权文件的测试目录
提交到仓库。真正无窗口游戏运行仍需要下节的独立 Android 环境和可信
完整离线输入。

可用 [合成整合包回归](benchmarks/headless-modpack-host.md) 生成 192 个顶层
Fabric 形状的 JAR 和 48 个嵌套 JAR，无需真实游戏、模组或下载。脚本也可
在自建临时副本中注入依赖、归档和收据损坏，验证实际 Core 的诊断与缓存
失效；不会对用户已有整合包注入故障。

## L3 x64 游戏实测

使用专门的 Android SDK x86_64 测试模拟器。安装 NDK、CMake、cargo-ndk 和 Rust 的 `x86_64-linux-android` 目标。测试使用独立包名 `io.opencore.headless`，仅在显式启用测试模块时构建。主机无需显示窗口，模拟器内仍保留真实 Android Surface 和 EGL 渲染。

```sh
python -B scripts/headless.py --levels 3 --fixture /data/test/files --instance demo --avd OpenCoreTest
python -B scripts/headless.py --levels 1,2,3 --fixture /data/test/files --instance demo --serial emulator-5554 --renderer mobileglues --goal ready --timeout 180
```

- `--avd` 用 `-no-window -read-only -no-snapshot` 启动临时模拟器，结束后关闭。默认端口 5672，可传 `--port`。已有模拟器请显式传 `--serial`，脚本将保持其运行。仅接受 x86_64 Android SDK 模拟器。已有同名应用时拒绝覆盖。
- 准备专用、可信、已安装好的离线测试数据。目录中需要 `runtime/` 和 `instances/demo/{instance.json,launch-profile.json,.minecraft/}`。实例 ID 须匹配。复制范围包括运行库、assets、libraries、versions、mods、config 和 options.txt。不要放入任何密钥或个人配置。脚本排除存档、账号目录、日志、运行库校验缓存及旧重映射结果，原目录保持只读。主机留出一份临时归档空间，模拟器留出至少两倍数据量和游戏缓存空间。
- 运行时使用离线身份，映射仅读缓存，禁用自动渲染器回退。默认 MobileGlues，也可选 `gl4es` 或 `angle`。必须在数据中准备相应渲染器。游戏会执行真实模组，请只运行可信整合包。
- 默认 `--goal ready` 要求游戏状态为 GameRunning、出现 READY 且随后实际提交至少三帧。当前 READY 需要 1.21.8、Fabric Loader 0.16.14 和内置游戏适配器。其他版本可显式选用较弱的 `--goal frames`，要求至少到达音频或图集阶段并继续出帧。此结果不保证已进入主菜单。两者都不验证画面内容、真实设备 FPS 或存档加载。
- 启动超时从 Activity 启动后计算。着色器加载失败、堆溢出、崩溃、观测到的回调异常或超时会导致失败。成功后请求正常退出，若进程仍在运行，约四秒后强制停止测试包。脚本核对 APK 哈希后卸载本次安装的包。若宿主进程被外部强制终止，可能需要手动清理专用测试环境。

## Agent 检查

L1 默认测试 [Agent 接口](AGENT.md)，包括模拟实例、配置并发修改、权限、MCP 握手和离线回放。日常开发可单独运行 `./gradlew :opencore-agent:testDebugUnitTest`。

在上面的 L3 命令后加 `--agent` 可验证真实游戏实例。测试从同一个会话读取实例、模组 JAR、MCP 启动快照和函数调用返回的提交帧数，再尝试未授权的停止操作。报告中的 `L3.game.agent` 记录 JAR 数量、五次审计、拒绝停止和四次只读调用的回放结果。测试进程负责最后退出游戏。无需模型或 API 密钥。

## 插件检查

L1 包括插件热切换、权限变更、撤销审批、版本回退、持久化及脚本约束。单独运行可用 `./gradlew :opencore-plugins:testDebugUnitTest`。不需要启动游戏或连接市场。

## 结果

默认写入 `build/headless/report.json`，可用 `--report` 指定其他文件。每个检查结束后原子更新。只有所有请求的检查通过才返回 0。缺失必需输入会返回非零。状态为 `running` 的报告尚未完成。

`checks[].name` 标明层级和失败模块。`elapsed_ms` 包括构建或传输等对应步骤的实际耗时。`L3.game.startup_ms` 是从 Core 会话开始到目标阶段开始的时间，排除安装、导入和清理。帧数是累计提交数，回调数是初始化入口次数，两者均不能换算成模组数量。
