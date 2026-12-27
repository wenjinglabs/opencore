# OpenCore 无窗口回归测试

在仓库根目录执行。需要 Python 3.11+、JDK 21、Rust、Android SDK 和项目构建环境。Windows 可将 `JAVA_HOME` 指向 JDK 21。Gradle 和 Cargo 默认使用离线模式，首次准备依赖时加 `--online`。Gradle Wrapper 自身、编译工具和 Android SDK 仍需预先安装。

| 层级 | 检查范围 | 是否启动游戏 |
| --- | --- | --- |
| L1 | Rust 工作区、Core、Agent 工具、Compose、优化代理、OpenBridge 的宿主机测试以及 Python 脚本测试 | 否 |
| L2 | 本地模组元数据和入口类、真实客户端 Mixin 注入点、加载器字节码 | 否 |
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
