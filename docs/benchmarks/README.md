# Android x86_64 · 实测记录 / Benchmark notes

<a id="first-open"></a>

## 全新安装后第一次打开 / First open

Android 14 · LDPlayer 14 · x86_64 · 6 vCPU · 4 GB · 1080 × 1920

| App | APK (MiB) | Java in APK (MiB) | 首帧 / First frame (ms) | Median | 首屏 / PSS (MiB) | Median |
|---|---:|---:|---|---:|---|---:|
| OpenLauncher 0.2.0-clean | 14.04 | 0.00 | 879 / 762 / 718 | **762** | 101.1 / 99.0 / 99.0 | **99.0** |
| FCL 1.3.5.4 | 164.18 | 98.34 | 806 / 774 / 585 | **774** | 119.9 / 124.8 / 123.8 | **123.8** |
| Zalith 2.9.3 | 180.87 | 98.30 | 506 / 701 / 703 | **701** | 72.3 / 77.3 / 76.2 | **76.2** |

**构建 / Builds**　OpenLauncher 0.2.0-clean (local debug, OpenCore `d35e086`) · [FCL 1.3.5.4](https://github.com/FCL-Team/FoldCraftLauncher/releases/tag/1.3.5.4) · [Zalith 2.9.3](https://github.com/ZalithLauncher/ZalithLauncher2/releases/tag/2.9.3) (official releases)

- 比较完整的 x86_64 APK。安装包按文件字节数计算，Java 列只统计 APK 中各 JRE 目录内文件的压缩字节数。OpenLauncher 按需下载运行库，因此包体差值不能用于估算首次进游戏的总流量或安装后占用。
- 每款应用全新安装 3 次，轮换顺序。每次首次打开均由 Android 报告为冷启动。记录首帧后不触摸屏幕，不登录，不启动游戏。OpenLauncher 显示首页，FCL 和 Zalith 显示协议页。页面内容、方向、联网行为和构建类型存在差异。
- 取 Android 返回的 `TotalTime`，不含安装耗时，也不代表可交互时间。命令返回后第 15、17、19 秒，按包名汇总主进程及其子进程的 PSS。每轮取三个采样的中位数，再取三轮中位数。PSS 按比例分摊共享内存。

These are complete single-ABI APKs. The Java column sums compressed JRE entries. OpenLauncher fetches runtimes later. Initial APK size cannot predict total traffic or storage through first play.

Each app was freshly installed three times in rotating order. Android reported a cold start each time. The first screens differ in content and orientation. OpenLauncher displayed Home, FCL and Zalith displayed terms. No taps, login or game launch. Build type and network activity can affect the results.

We used [Android first-frame timing](https://developer.android.com/topic/performance/vitals/launch-time) from `TotalTime`, excluding installation. This does not measure time to interaction. We summed [process PSS](https://developer.android.com/tools/dumpsys#meminfo) across the package and its named processes at 15, 17 and 19 seconds after the launch command returned. The chart shows the median of the three run medians.

```sh
adb shell am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n "$PACKAGE/$ACTIVITY"
adb shell ps -A -o PID,NAME
adb shell dumpsys meminfo "$PID"
```

[各包的 SHA-256、入口、顺序和采样 / APK hashes, activities, run order and samples](android-x64.json)

<a id="launcher-game"></a>

## 152 模组游戏实测 / Three launchers in one modpack

[The Vanilla Experience 7.28](https://modrinth.com/modpack/the-vanilla-experience/version/s0dIxtYD) · Minecraft 1.21.8 · Fabric Loader 0.16.14 · Android 14 · LDPlayer 14 · x86_64 · 2 GB · 6 vCPU · 240 Hz

| 指标 / Metric | OpenLauncher 0.2.0-clean QA | [FCL 1.3.5.4](https://github.com/FCL-Team/FoldCraftLauncher/releases/tag/1.3.5.4) | [Zalith Launcher 2.9.3](https://github.com/ZalithLauncher/ZalithLauncher2/releases/tag/2.9.3) |
|---|---:|---:|---:|
| 启动至标题 / Script to title (s) | 29.62 | 41.33 | — |
| 启动至进世界 / Script to join (s) | 36.09 | 47.91 | — |
| 静止 / Stationary (FPS) | 210.32 | 147.35 | — |
| 转视角 / Camera pan (FPS) | 206.76 | 173.80 | — |
| 转视角 P95 / Pan P95 (ms) | 8.33 | 8.33 | — |
| 转视角最长间隔 / Longest pan interval (ms) | 41.67 | 50.00 | — |
| 应用合计 / Median total app PSS (MiB) | 1,070.9 | 1,287.4 | — |
| 转视角期间宿主 CPU / Host CPU during pan | 31.3% | 35.6% | — |
| 转视角期间宿主可用内存 / Host available (MiB) | 5,098 | 1,330 | — |

**未完成的测量 / Missing results**

- 破折号表示没有取得同口径结果。Zalith 未进入世界。Android 的退出记录与低内存日志均确认系统因内存不足终止游戏进程。进程从创建到收到终止信号约 155 秒，这段时间不能用作启动成绩。测试副本最初因资源目录不可写而在启动 JVM 前中断，修正目录权限后才开始本轮计时。应用还报告过控制布局目录的写入警告。
- FCL 在游戏内采样完成后保存世界并回到标题页。保存日志约 22 秒后，Android 也因低内存终止了 FCL 进程。OpenLauncher 当轮正常保存并返回。单次结果不代表其他设备上的成功率。
- Dashes indicate unavailable measurements. Android recorded a low-memory kill before Zalith entered the world. The approximately 155 s process lifetime is not a launch time. A staging permission error was corrected before timing the game run. The app also logged a control-layout write warning. FCL completed the samples and saved the world. Android stopped FCL for low memory about 22 s after the save, after the title screen returned. OpenLauncher returned normally.

**对齐条件 / Controls**

- 每款一轮，OpenLauncher 复用下节的新版数据。三款使用同一份本地游戏资源、152 个模组 JAR、135 份覆盖配置和同一份存档。以文件哈希核对输入。Fabric 日志中的总加载项包含嵌套组件等，OpenLauncher 报告 199 项，FCL 报告 198 项。没有把这个总数当作整合包文件数。
- 目标设置为 1920 × 1080、视距 6、模拟距离 5、关闭垂直同步、帧率不限、Java 21、堆上限 1,024 MiB。三者均选择 Krypton，实际二进制版本并不完全一致。只在已进世界的两款中确认了画面分辨率和游戏选项。
- One run per app. The OpenLauncher result is the updated build in the next section. All three used the same verified pack files, game resources and save. The archive contains 152 mod JARs and 135 overrides. Loader counts include components beyond top-level JARs (199 and 198). Targets were 1080p, 6-chunk view distance, 5-chunk simulation distance, uncapped FPS, VSync off, Java 21 and a 1,024 MiB heap. All selected Krypton, with different library builds. Output resolution was verified only for the two completed runs.

**测量口径 / Method**

- 已预置游戏文件。从启动脚本开始执行界面检查计时，标题成绩包含纹理加载后统一等待的 4.8 秒。进入世界的终点是本地服务器记录玩家登入，包含点击和选档。启动器各自的文件检查和加载器准备包含在内。手动点击的耗时可能不同。
- 通过 SurfaceFlinger 的实际呈现时间戳计算帧率。相同滑动指令，转视角窗口约 10 秒。OpenLauncher 取游戏 SurfaceView，FCL 取 JVMActivity 窗口。窗口可能包含控件刷新，触控灵敏度和图层差异会影响结果。每款取 36 个站立和滑动阶段的应用合计 PSS 采样值的中位数。OpenLauncher 将启动器与游戏进程的 smaps_rollup 相加，FCL 为单进程，以 dumpsys meminfo --local 采样。
- Timing starts with scripted UI checks on installed instances. Title detection includes a common 4.8 s wait after texture loading. Join includes world selection and ends at the local server login log. Launcher checks and loader preparation are included.
- We used Android SurfaceFlinger presentation timestamps and the same swipe commands for about 10 s. OpenLauncher used its game SurfaceView, FCL its JVMActivity window. Overlay redraws, input sensitivity and different layers can affect the results. The memory figure is the median of 36 combined PSS samples during stationary and pan phases. We summed launcher and game smaps_rollup for OpenLauncher and sampled the single FCL process with dumpsys meminfo --local. Host load differed between runs. These are observations from an emulator, not predictions for ARM phones.

[启动器对照数据 / Comparison data](game-launchers-x64.json)

<a id="in-game"></a>

## 游戏内对照 / In-game comparison

**OpenLauncher only** · Android 14 · LDPlayer 14 · x86_64 · 6 vCPU · 2 GB · 1920 × 1080 · 240 Hz

[The Vanilla Experience 7.28](https://modrinth.com/modpack/the-vanilla-experience/version/s0dIxtYD) · Minecraft 1.21.8 · Fabric Loader 0.16.14 · 152 JARs · 135 overrides

| 指标 / Metric | MobileGlues | Krypton GL4ES |
|---|---:|---:|
| 转视角 / Camera pan (FPS) | 110.00 | 206.76 |
| P95 (ms) | 16.67 | 8.33 |
| 最长帧间隔 / Longest interval (ms) | 37.50 | 41.67 |
| 游戏进程 / Median game PSS (MiB) | 1,023.5 | 1,000.9 |
| 合计峰值 / Peak combined PSS (MiB) | 1,133.6 | 1,131.7 |
| 点击到进世界 / Time to join (s) | 37.48 | 36.09 |
| 转视角时宿主机 CPU / Host CPU during pan | 34.0% | 31.3% |

同一存档，视距 6，模拟距离 5，关闭垂直同步，帧率不限，堆上限 1,024 MiB。每版一次，使用独立测试包名。通过 SurfaceFlinger 统计约 10 秒转视角窗口内的呈现帧间隔。游戏进程 PSS 取站立与转视角阶段中位数，合计峰值取同一次采样中启动器和游戏之和的最大值。

同一轮改了渲染器和堆策略，无法拆分单项收益。宿主机负载也有变化。本节仅对比 OpenLauncher 两个版本。跨启动器结果见上节。

One run per OpenLauncher test build with the same save, 6-chunk render distance, simulation distance 5, VSync off, uncapped FPS and a 1,024 MiB heap. [SurfaceFlinger presentation intervals](../ARCHITECTURE.md#x86_64-performance-checks) cover about 10 seconds of camera movement. Game PSS is the median over stationary and pan samples. The combined peak uses simultaneous launcher and game samples.

Renderer and heap policy changed together, and host load varied. The result cannot isolate a single change. See the preceding section for the cross-launcher measurements.

<a id="core-memory"></a>

## 只更换 OpenCore 的单轮对照 / Core-only paired run

The Vanilla Experience 7.28 · Minecraft 1.21.8 · Fabric 0.16.14 · Android 14 · LDPlayer 14 · x86_64 · 2 GB · 6 vCPU · 240 Hz

| 指标 / Metric | 基线 / Baseline | 新策略 / Adaptive |
|---|---:|---:|
| 点击到标题 / Tap to title (s) | 30.19 | 31.63 |
| 点击到进世界 / Tap to join (s) | 38.05 | 38.89 |
| 静止 / Stationary (FPS) | 161.90 | 167.09 |
| 转视角 / Pan (FPS) | 180.74 | 161.44 |
| 转视角 1% Low (FPS) | 44.23 | 53.58 |
| 转视角 P95 / P99 (ms) | 8.33 / 12.50 | 12.50 / 16.67 |
| 最长转视角帧间隔 / Longest pan interval (ms) | 50.00 | 41.67 |
| 转视角 ≥25 ms 的帧间隔 / Pan intervals ≥25 ms | 22 | 4 |
| 转视角 GC 停顿合计 / Pan GC pauses (ms) | 128.135 | 48.339 |
| 转视角 G1 重新标记 / Pan G1 remark pauses | 7 | 0 |
| 转视角年轻代回收时已提交堆中位数 / Median committed heap at young GC during pan (MiB) | 472 | 508 |
| 游戏进程 PSS 中位数 / Median game PSS (MiB) | 1,004.5 | 1,022.1 |
| 游戏与启动器合计 PSS 中位数 / Median combined PSS (MiB) | 1,075.3 | 1,089.7 |
| 全程合计 PSS 采样峰值 / Sampled combined peak (MiB) | 1,158.3 | 1,178.7 |

**结果**　长停顿减少，1% Low 提高。平均转视角帧率、P95、P99、进世界用时和内存占用均变差。两轮宿主机负载不同，不能把差异完全归因于 Core。

**Outcome**　The longest stalls were less frequent and the 1% low improved. Average pan FPS, P95, P99, join time and memory usage regressed. Host load varied, so this pair cannot isolate the effect of the Core changes.

| 转视角片段 / Pan segment | FPS 前 → 后 | 宿主机平均 CPU / Host CPU | 宿主机最低可用内存 / Min available (MiB) | ≥25 ms |
|---|---:|---:|---:|---:|
| 1 | 179.72 → 192.61 | 43.5% → 42.3% | 5,184 → 1,477 | 8 → 0 |
| 2 | 178.01 → 157.84 | 47.7% → 61.0% | 4,032 → 1,368 | 10 → 0 |
| 3 | 184.51 → 134.04 | 47.7% → 68.2% | 3,820 → 1,264 | 4 → 4 |

**条件**　每版进世界一次。对比 OpenCore `e87c7a6` 与 `8389219`，两版使用同一个 OpenLauncher `6654ec8` 测试宿主、同一包名、同一份启动前数据。核对 152 个模组 JAR、135 份配置、存档、启动参数文件和游戏选项的哈希。Java 21、Krypton GL4ES、1920 × 1080、视距 6、模拟距离 5、关闭垂直同步，帧率不限。宿主两次均显式指定 1,024 MiB 堆上限，启用 BALANCED 和 compactHeap。实测覆盖小堆调优。未指定上限时的自动预算由独立测试覆盖。

**口径**　从发出开始游戏的点击指令计时。标题页包含纹理加载后的固定 4.8 秒等待，进世界以本地服务器登入日志为准。两轮均开启相同的 GC 诊断。三段转视角在同一次游戏内连续采样，合计 29.63 / 29.56 秒、5,356 / 4,772 个实际呈现间隔。仅合并各段内部间隔。按总帧数与总时间求平均 FPS，1% Low 取最慢 1% 帧间隔平均值的倒数，帧数向上取整。长帧按毫秒保留两位小数后计数。GC 统计按停顿结束时间落入采样窗口的事件计算。游戏内 PSS 为静止与转视角阶段的 62 个同步采样点中位数，全程峰值包含保存退出。

**Controls and timing**　One launch per build, same host APK sources and restored inputs. Only the Core DEX and native library changed. The host used the same explicit 1,024 MiB heap ceiling, BALANCED with compactHeap, Java 21, Krypton GL4ES, 1080p, distances 6/5, VSync off and uncapped FPS. Automated tests cover the separate automatic ceiling path. Launch timings start with the play tap command. Title detection includes a fixed 4.8 s wait after atlas loading. Join ends at the local server login log.

**Sampling**　Three pan windows in a single session per build. FPS pools 5,356 / 4,772 presented intervals over 29.63 / 29.56 seconds, excluding gaps between windows. The 1% low uses the mean duration of the slowest 1% of intervals rounded up in count. Long intervals are counted after rounding to 0.01 ms. Both runs logged GC pauses with the same options. Pauses are assigned by end timestamp. In-game PSS uses 62 paired samples per build. The peak includes saving and exiting.

[输入哈希、帧间隔分布与内存采样 / Hashes, interval histograms and memory samples](core-memory-x64.json)

<a id="adaptive-x64"></a>

## 游戏内自适应调节 / Adaptive rendering on x86_64

本次只比较 OpenCore `a53873f` 与加入 `opencore_game` 的测试版。两版各进同一存档一次。新版进世界早 1.28 秒，转视角 1% Low 高 3.41 FPS。平均帧率略降，内存中位数增加。最后一段转视角降低了部分特效。单轮数据不足以确认稳定增益。

One launch per build, with the same save restored. The candidate reached local login 1.28 s earlier and had a higher pan 1% low. Mean FPS fell slightly and median PSS rose. Effects changed on the last pan. These observations do not establish a repeatable speedup.

| 指标 / Metric | 基线 / Baseline | 自适应 / AUTO | 变化 / Delta |
|---|---:|---:|---:|
| 点击到标题 / Tap to title (s) | 30.50 | 29.18 | −1.32 |
| 点击到进世界 / Tap to join (s) | 37.21 | 35.93 | −1.28 |
| 静止 / Stationary (FPS) | 196.99 | 193.39 | −3.60 |
| 静止 / Stationary 1% low (FPS) | 80.00 | 82.62 | +2.62 |
| 转视角 / Pan (FPS) | 219.59 | 217.89 | −1.70 |
| 转视角 / Pan 1% low (FPS) | 90.00 | 93.41 | +3.41 |
| 转视角 / Pan P95 / P99 (ms) | 8.33 / 8.33 | 8.33 / 8.33 | 0 / 0 |
| 转视角最长帧 / Longest pan interval (ms) | 50.00 | 25.00 | −25.00 |
| 转视角 ≥25 ms / Pan intervals ≥25 ms | 1 | 1 | 0 |
| 转视角 GC 暂停总计 / Pan GC pauses (ms) | 60.89 | 57.75 | −3.14 |
| 游戏 PSS 中位数 / Game median (MiB) | 1,021.7 | 1,045.5 | +23.8 |
| 合计 PSS 中位数 / Combined median (MiB) | 1,092.4 | 1,113.5 | +21.1 |
| 游戏内合计峰值 / Combined in-world peak (MiB) | 1,109.0 | 1,126.2 | +17.2 |
| 全程合计峰值 / Combined session peak (MiB) | 1,195.1 | 1,195.1 | 0.0 |

| 转视角 / Pan | 平均 FPS / Mean | 1% Low | 宿主机 CPU / Host CPU | 新版档位 / AUTO level |
|---|---:|---:|---:|---:|
| 1 | 213.76 → 216.69 | 91.03 → 91.03 | 33.8% → 33.5% | 1 |
| 2 | 224.90 → 224.30 | 104.15 → 95.17 | 32.0% → 33.8% | 1 |
| 3 | 220.14 → 212.68 | 78.81 → 96.00 | 33.3% → 40.5% | 2 |

**条件与采样**　OpenLauncher `6654ec8` 测试宿主，The Vanilla Experience 7.28，Minecraft 1.21.8，Fabric Loader 0.16.14。核对原包 152 个 JAR、135 份覆盖配置、存档、游戏选项和启动配置的哈希。新版通过 `fabric.addMods` 单独加载适配器，Fabric 总加载项 199 → 200。雷电 14，Android 14 x86_64，6 vCPU，2,048 MiB，240 Hz 虚拟显示。Java 21 堆上限 1,024 MiB，Krypton GL4ES，1920 × 1080，视距 6，模拟距离 5，关闭垂直同步，不限帧。

计时从点击开始的命令起算。标题包含纹理加载后固定等待 4.8 秒，进世界取本地玩家登入日志。Android SurfaceFlinger 的游戏图层记录了 6,509 / 6,454 个转视角呈现间隔，共 29.64 / 29.62 秒。合并三段并排除段间停顿。1% Low 取最慢 1% 间隔的平均时长再求倒数，样本数向上取整。25 ms 阈值按 0.01 ms 四舍五入。游戏内合计内存先把游戏与启动器同步 PSS 相加，再取 63 / 62 次采样的中位数，含进世界后的预热。全程峰值包含退出。两轮启动时 Android 可用内存分别为 1,167.5 / 1,129.6 MiB。

**调节记录**　新版静止和前两段转视角为 1 档。第三段出现 Android 内存压力，升至 2 档，实体阴影淡出距离从 16 格缩到 12 格，环境特效采样上限由 667 降到 334。此时宿主机负载也变化了。到最后一段结束前，已记录 10,916 次临时列表复用，未触发后台区块延期。计时结束后测试入口依次下发 `OFF → RELIEF → AUTO`，游戏回报版本号 2、3、4。测试入口仅用于对照 APK。

**复核范围**　实测版本在每次判断循环上限时累计环境特效计数，一次完整的 334 次循环判断了 335 次。数据文件仅对该计数除以 335，帧率、延迟、内存和调节档位均独立采样。交付版在循环结束时计一次，调节预算未变。只做离线复核，未重跑游戏。最终 JAR 的 8 处挂钩已用同版客户端字节码检查。离线测试覆盖 291 次特效循环和 4,096 个模拟待重建区块的排队逻辑。

**Setup and method**　Same OpenLauncher `6654ec8` QA host, restored The Vanilla Experience 7.28 (152 JARs, 135 overrides), Minecraft 1.21.8, Fabric 0.16.14. The adapter loaded separately, bringing Fabric's component count from 199 to 200. LDPlayer 14, Android 14 x86_64, 6 vCPUs, 2,048 MiB, 240 Hz virtual display. Java 21, 1,024 MiB heap cap, Krypton GL4ES, 1080p, distances 6/5, VSync off and unlimited FPS. Timing starts at the play command. Title includes a fixed 4.8 s wait. Join ends at the local login log. Android SurfaceFlinger recorded 6,509 / 6,454 intervals across three pan segments in 29.64 / 29.62 s excluding gaps. The 1% low inverts the average of the slowest 1% of intervals, rounded up in count. PSS uses 63 / 62 paired in-world samples including warm-up. The session peak includes exit.

**Interpretation**　Android memory pressure rose during the last pan. Level 2 reduced the shadow fade radius to 12 blocks and the ambient sample limit to 334. Host CPU load also changed. The game reported 10,916 staging list reuses and zero deferred rebuilds through the last pan. Mode confirmations for `OFF → RELIEF → AUTO` came after timing. The measured build counted 335 loop checks per reduced ambient tick. Only that diagnostic was divided by 335. The delivered build counts once per completed loop with unchanged budgets. The final adapter passed an offline eight-hook check and synthetic tests without another game run.

[输入哈希、帧间隔、同步 PSS、策略回执与构建差异 / Evidence and build hashes](adaptive-x64.json)

## 启动阶段分析 / Startup profiling

[152 个模组的启动时间花在哪里](startup-profile.md) · [Client timings, entry point rankings and sample counts](startup-profile-x64.json)

## Rust 宿主预热图 / Rust host-only warm mod graph

[192 个合成模组的预热图测试、原始对照数据与复现方法 / Host test-profile warm graph benchmark](warm-mod-graph-host.md)

## Rust 启动完整性校验 / Rust managed receipt preflight

[1,226 个合成文件的有界并行校验对照、原始数据与复现方法 / Bounded parallel receipt verification host benchmark](receipt-preflight-host.md)

## 共享资源索引比较 / Shared asset-pool index comparison

[有界流式比较的峰值分配、计时与复现 / Host streaming index comparison benchmark](asset-pool-streaming-host.md)

[未采用的 SHA-1 缓冲复用实验与诊断数据 / Rejected SHA-1 scratch-buffer experiment](sha1-buffer-experiment.md)

## 原生输入队列 / Native input queue (host only)

[批量 FIFO 取出、环绕、生产者与消费者回归、计时原始数据 / Bounded native input drain A/B](input-queue-host.md)

## 原生窗口版本号检查 / Native surface generation (host only)

[每帧已附着窗口的标量 generation 快速路径、生命周期回归、原始对照数据 / Attached surface generation wait A/B](surface-wait-host.md)

## 资源索引结构校验 / Asset-index schema validation (host only)

[十万条资源索引的预热/启动检查、峰值分配、错误行为对照与复现 / Dense asset-index validation host A/B](asset-index-validation-host.md)

## 无窗口 Core 整合包宿主回归 / Headless Core modpack exercise

[192 个合成模组与 48 个嵌套 JAR 的实际 Core 检查、缓存失效回归及宿主计时 / Synthetic installed-pack health and prewarm host exercise](headless-modpack-host.md)

## 真实整合包的无窗口 Core 检查 / Real modpack archive Core test

[The Vanilla Experience 7.28 的 152 个真实模组 JAR、47 个嵌套 JAR、依赖提示与预热计时（不启动游戏）/ Real archive graph and host prewarm evidence](the-vanilla-experience-7.28-core-host.md)

[Release 首次扫描、读路径与编译级别 A/B 实验（均未作为生产优化合入）/ Optimized cold-scan experiments](the-vanilla-experience-7.28-optimized-cold.md)


## 跨层 ARM64 / HotSpot / renderer 性能分析

[面向 Minecraft Java 手机版的逐项源码分析](../performance/README.md) · [同代 Surface 尺寸](surface-size-host.md) · [Mixin 启动反射热路径](mixin-field-lookup-host.md)
