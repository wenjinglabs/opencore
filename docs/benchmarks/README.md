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

同一轮改了渲染器和堆策略，无法拆分单项收益。宿主机负载也有变化。没有竞品的游戏内数据，也没有 ARM64 手机结果。

One run per OpenLauncher test build with the same save, 6-chunk render distance, simulation distance 5, VSync off, uncapped FPS and a 1,024 MiB heap. [SurfaceFlinger presentation intervals](../ARCHITECTURE.md#x86_64-performance-checks) cover about 10 seconds of camera movement. Game PSS is the median over stationary and pan samples. The combined peak uses simultaneous launcher and game samples.

Renderer and heap policy changed together, and host load varied. The result cannot isolate a single change or predict performance in other launchers or on ARM64 phones.
