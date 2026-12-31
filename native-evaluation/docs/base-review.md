# OpenCore / Rust-only Android 引擎：固定源码审查
核验日期：2026-12-31。仅查看第一方 GitHub 的分支引用、仓库元数据、许可、清单、纯文本源代码和 CI 配置；不下载二进制、游戏 JAR、素材或整合包，不运行上游脚本。此报告不是整机跑分或法律意见。

## 选型：建议先验证已具有 Android 后端的 MIT 冻结点
- **首选基线：** [Starling 97dd36553a67cbd7af3038603464f7725b9efaa0](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0)。这是 Horizon 26.3 系的 Android 快照，不是 Sunrise。其[本身的 LICENSE](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/LICENSE) 是 MIT，[现行 LICENSE §1](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/LICENSE#L12-L20) 也点名这个完整哈希；仍须履行各组件的许可、保留许可通知、筛除无分发权的资产/商标。此基线已有 ARM64 NativeActivity、输入和 GPU 后端，能避免完全从零重做 Android。历史冻结意味着我们自己承担安全更新、上游版本、原生 API 移植、设备驱动回归；不自动追 HEAD。不必维护两套引擎。
- **当前 Starling：** 官方 [starling 分支 f1a187f08476fd77fd866b426e273d811cc119e7](https://github.com/starling-client/starling/tree/f1a187f08476fd77fd866b426e273d811cc119e7)。GitHub [repo metadata](https://api.github.com/repos/starling-client/starling) 的 parent/source 都标 Horizon，但 README 明确写[以前 Horizon、现在 Sunrise](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/README.md#L138-L150)；[Cargo 实际依赖 sunrise-client，winit NativeActivity](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/crates/sunrise-android/Cargo.toml#L10-L32)。[冻结点 README](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/README.md#L23-L35) 将当时正式版和基于 Sunrise 的预览版清楚区分。[版本同步记录](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/docs/creators/api-changes/sunrise-sync-3.md#L1-L6) 列出一次同步的两个 Sunrise 提交，是历史证据而非当前最新上游版本断言。当前游戏面向 26.3，内容包和与准确版本匹配的 ARM64 原生 Rust 模组用 .smod，不直接执行 Java JAR 或旧 .hmod，现版 Android crate 也关闭 WASM mod。[模组说明](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/README.md#L99-L110)。**最新代码不是 MIT**：PolyForm Shield + Starling Additional Terms [§2–3](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/LICENSE#L28-L82) 限制 fork 及同组启动器、发布页上的售卖、付费入口、广告等，并要求公开源代码及独立身份。它可作为独立参照、适合条件相符的公开免费 fork；不要直接合入需要保留产品商业化灵活度的代码库。
- **当前 Horizon：** [main fbc79840a77ce5da368030e4471ab0f0b67fbfe0](https://github.com/horizon-rust/horizon/tree/fbc79840a77ce5da368030e4471ab0f0b67fbfe0) 面向 26.4.1，[README](https://github.com/horizon-rust/horizon/blob/fbc79840a77ce5da368030e4471ab0f0b67fbfe0/README.md#L44-L59) 说明其自己的 .hmod（内容、原生及沙箱 WebAssembly），非 Java JVM；发布入口主要面向 Windows/macOS/Linux，Cargo 工作区另含 iOS 并非已有可直接搬用的 Android 发行版。项目自身作品[GNU LGPLv3 或更新](https://github.com/horizon-rust/horizon/blob/fbc79840a77ce5da368030e4471ab0f0b67fbfe0/README.md#L97-L101)；保留替换/重新链接、许可/通知和适用源码义务需单独核查。可跟踪新版功能、安全修复，不是本轮手机验收的首选。

## 已验证可利用的实码（全部指冻结点）
1. [horizon-android/Cargo.toml](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-android/Cargo.toml#L9-L33) 的 cdylib → [android_main、mod host](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client/src/android_lib.rs) → horizon-client。游戏主循环原生 Rust；Android Activity/JNI、工具链与资源导出不是“所有层都无 Java”。默认 ARM64 的 [build_apk.py](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/packaging/android/build_apk.py#L50-L62) 和 [CI](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/.github/workflows/android.yml#L46-L82) 提供明确输入；SDK build-tools 35.0.0 / platform 36, NDK r28c, cargo-ndk, 实际 CI 文件钉 Rust 1.99.1，JDK 25，Python 3.10+。构建脚本可自动拉编译输入，不能假设断网首次构建成功。仅自有素材合成测试不需要完整 APK；真实 26.3 游戏/对照使用用户合法自有文件，不共享派生包，不下载游戏资源或音乐。
2. [wgpu 后端选择](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx.rs#L2274-L2293)：常规 Android 自动 Vulkan 优先，失败再试 GL，非第二个游戏引擎；[设备申请](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/surface_setup.rs#L156-L180) 已偏向低内存分配。ARM64 默认 manifest 要求 Vulkan，其他 ABI 可改为可选；旧机不等于一定可用。[纹理图集](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/docs/android-armv7.md#L49-L72) 的默认 256MiB 是方块精灵预算，并非进程峰值，别再把此数当全局限额。先量哪些长期驻留：CPU 区块、网格 staging/arena、纹理集、驱动/图形分配，GPU 与 PSS 可能重叠，不直接求和。
3. [PalettedContainer](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-core/src/paletted.rs#L232-L270)：同质 16³ 节存单值、不建索引数组；少量方块类型用 palette 和按位打包的 u64；有构造/读写/变化与校验方法。4 位存 4096 项需 2048 bytes 的打包字（**不含** palette、结构体、容量填充）；不能拿它充当整个区块或进程占用。测试可直接生成 id，无作者资产。
4. [冻结点模组说明](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/README.md#L97-L106)：.hmod 数据无需编译，原生 Rust 插件需匹配当前准确客户端/ABI，不能与现在 Sunrise .smod 混用，不承诺任意 Fabric/Forge 模组可跑。先用原创的简单配方/方块交互测试实际事件与保存/重载，再谈大整合包；对于离线部署不要依赖上游在线编译服务。

## 如何验收性能（拟定目标，不是实测）
- M0 可在干净环境离线：只测已审过的 palette 纯 Rust 源，原创稀疏方块与均质、16→17 类型、256→257 类型、段边界、保存读回；与朴素 u32[4096] 逐元素比较，报告实分配、操作吞吐与 p95。ARM64 ELF/交叉编译仅说明 ABI，不等于 Android 性能或完整渲染。
- M1 单一原生引擎 + Android 输出，固定一张原创纹理、10 分钟可重复路线，视距 6、720p/低画质/无额外光影、同机种子/FPS 上限；实际方块交互、后台恢复、存档重载通过。第一轮建议在 4–6 GB 真机上设 p95 ≤33.3ms、p99 ≤50ms 为目标；将总游戏相关进程峰值 PSS ≤600MiB 仅作为轻量 fixture 预算草案，先测冻结点对照，分开报 GPU 和准备阶段峰值。每设置 ≥5 次，记温度/频率、切出后占用；完整 26.3 整合包另报，绝不外推。
- 初次选择先固化许可审计、素材来源与最小源码集；[历史 notices](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/THIRD_PARTY_NOTICES.md) 明列个别过往不合规来源、已替换版本及第三方例外，不能把整个 Git 历史、第三方或资源都标成 MIT。此轮没有直接运行手机或对战 FCL，不作 FPS、内存或整合包完整兼容的结论。

## 补充：用户询问新版与 MIT 冻结版谁更快

固定源码提交对比，不把最新版本号当成实测性能：
- 两边 [Android 性能文档（新）](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/docs/starling-performance.md) /
  [旧](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/docs/starling-performance.md)
  仍基于 2026-10-28 Starling 0.1.2 的单机数据，非这两个 SHA 的 A/B。不同视距、
  分辨率、帧限、编译 profile 均会改变结果；不能据此问新版快多少。
- 新的 [paletted.rs](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/crates/sunrise-core/src/paletted.rs#L579-L700)
  有额外压缩区段快速查询；新的
  [section_upload.rs](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/crates/sunrise-client-render/src/gfx/section_upload.rs#L78-L129)
  增加普通方块实体的可见 section 过滤，和旧实现也不是同一路径。额外测试
  是验证逻辑优化方向，而非复制受后续许可约束的源码。
- 旧 [worker](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-threads/src/jobs.rs#L205-L213)
  使用 guest stack helper，ARM64 预留 128+8 MiB 虚拟栈；新
  [worker](https://github.com/starling-client/starling/blob/f1a187f08476fd77fd866b426e273d811cc119e7/crates/sunrise-threads/src/jobs.rs#L205-L215)
  栈构建改为 8 MiB。虚拟预留减少不代表每 worker 立即节省 128 MiB PSS。
  32 MiB GPU arena 常规页增长上界及已有 Vulkan 路径、自动校准已在旧版。
- 新版可能有更好的理论性能潜力，同时可能有不同的功能成本/回归；
  没有同机数据不能给整体 FPS 或内存排名。现阶段选择可逐项审查授权的
  冻结点作为候选，从自己的同场景基线出发。
