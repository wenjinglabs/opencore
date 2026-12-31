# 原生 Rust 引擎评估（Android ARM64）

**产品方向：单一 Rust 原生游戏引擎，高性能、低内存；不采用 JVM 游戏
运行时或双引擎作为产品方案。** 目标是让手机上的精选原生整合包保持明确
定义的玩法体验，而不是保证原样运行任意 Fabric/Forge 二进制模组。

这是隔离的源码与算法评估分支，不是可玩的游戏 APK、不代表已经移植整个游戏。另有不含游戏素材的 ARM64 基准测试 App。
原 Java OpenCore 历史分支保留。本目录没有 Mojang 游戏文件、模组 JAR、
资源、音乐、账号、上游 APK 或上游完整引擎。只在测试目录获取
明确列出的区块存储与渲染器 Rust 源码和许可/通知；不会运行上游游戏准备脚本。

## 底座选择

先评估 [Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0)，
历史 Horizon 26.3 + Android ARM64 Vulkan 后端的 MIT 快照。
其根许可证和当前 Starling 的历史许可条款指明这一提交，但第三方清单记录
历史授权纠错，**不能据此认为整仓都是无条件 MIT**。只针对经路径/哈希核验的区块调色板、位存储、terrain arena 和流式调度模块开展隔离研究，并保留许可及出处。

Starling 当前 f1a187f 已迁 Sunrise 及较新 Shield+附加条款，
竞争性分叉和商业发行有约束；不把较新代码混入商业产品。
Horizon 当前 fbc7984 为 LGPL-3.0-or-later 自有代码且桌面支持为主。
两套不是可以直接混用的 ABI、模组格式或构建树。

**没有发现当前 Starling 与 MIT 冻结版在同一手机同一设置的 A/B。**
其现有 Android 性能文档重复的是较旧测试；较新代码有新的区块扫描路径
和不同的 worker 虚拟栈预留（栈地址空间≠常驻内存），不能证明总游戏更快。
选择历史候选是为了许可及 Android 基础的评估，不是声称它目前最快。

- [底座/Android 源码审查](docs/base-review.md)
- [许可、第三方代码、游戏资源边界](docs/provenance-review.md)
- [TVE 7.28 整合包的清单与候选玩法](docs/pack-review.md)
- [152 个精确版本的元数据清单](docs/tve-7.28-inventory.csv)
- [最初真实 Rust 区块存储实验](experiments/palette/README.md)
- [自适应区段构造、有界 scratch 与 GPU 分配候选机制](experiments/palette/mechanisms-2/README.md)
- [渲染器空闲区间、扩容与压力回收实验](experiments/arena/README.md)
- [流式调度饱和短路、区段预算与候选缓冲](experiments/streaming/README.md)
- [过期 Mesh 工作、锁外释放及队列诊断](experiments/queue/README.md)
- [OpenCore Bench 0.1.0 ARM64 无素材真机基准测试 APK 源码与验收](phone-bench/README.md)
- [自适应 Top-K 精确选择候选与反例](experiments/adaptive-topk/README.md)
- [OpenCore Adaptive Bench 0.2：三臂、热配置、冷更、Workers/D1 上报](phone-bench-v2/README.md)
- [近地形网格边界、可见面和压缩内存独立实验](experiments/mesher/README.md)
- [网格热点第二轮：位集合、内存拒绝和恢复成本](experiments/mesher-refinement/README.md)
- [网格热点第三轮：容量精确申请、生命周期和 ARM CLI](experiments/mesher-followup/README.md)
- [ARM64 实际链接、结构化分流和稀疏成功缓存](experiments/mesher-device/README.md)
- [一键离线 Renderer Bench 0.1 ARM64 测试应用](renderer-bench/README.md)
- [启动器 0.1 预览、反馈及性能/崩溃上报闭环](launcher-preview/README.md)
- [原创 Rust 可交互体素世界最小切片](voxel-slice/README.md)
- [体素 0.2：四分区缓存、紧凑网格及原始路径对照](voxel-opt/README.md)
- [真实 Minecraft 1.21.8 无头参考与只读存档探针](mc-headless/README.md)
- [Android ARM64 构建条件与 A/B 真机验证计划](docs/android-ab-plan.md)
- [同画质流畅度、每瓦性能、正确性与全指标验收门槛](docs/quality-gates.md)
- [原创配方内容包静态 pilot](pack-pilot/README.md)（只有 manifest/recipe/ZIP 验证，尚未加载进游戏）

## 性能/内存约束优先

1. **数据布局**：均一 section 零堆 payload；方块/生物群系采用紧凑位
   存储，热循环按连续行/批次读，保持原有存档/网络语义。不要重复实现
   已有 palette 压缩或已有 GPU 缓冲回收逻辑。
2. **严格预算**：显式统计 active/cold section、worker scratch、待处理队列、
   CPU mesh、GPU live/spare/in-flight copies。每类设上界，内存压力回收冷
   工作，不用无限缓存换短时 FPS。GPU buffer 峰值须计复制期间旧/新两份，
   RSS/PSS 另测。
3. **移动 Vulkan**：固定相同渲染质量、视距和可见场景，用跳帧长尾而非最高
   FPS 衡量；实测热稳定之后 P95/P99、峰值 PSS/Graphics、tick、温控、
   功耗。查明 GPU/CPU/带宽瓶颈再优化，不能降分辨率冒充性能提升。
4. **玩法**：优先共享原生数据定义、少量对照过的事件规则，编译自有可信
   代码随产品发行；不为无限 Java 模组兼容引入重型运行时，也不复制不明
   授权的模组源/资源。只读原存档克隆，缺少玩法/注册身份时报告不兼容。
5. **验证门槛**：开发阶段逐模块 headless 语义对照；编译 AArch64 对象
   不是 Android 运行；真机以同种子/路径、相同画质、相同实际帧限与热状态
   交错配对测量。兼容/性能数字不存在就报告未知。未经授权确认不分发
   完整游戏资产/上游构建产物。Android 包装薄壳可为 Kotlin/JNI，游戏循环
   仍为 Rust；构建所需工具不是产品游戏引擎。

## 下一道完整游戏门

核实历史快照全路径依赖/授权与资源准备；隔离构建指纹；获得合法游戏
输入后才测试 APK 和 Vulkan 实机运行。先完成一份明确清单的小型原生包：
声明式配方加一个服务端事件，不用假装 152 个 Java 模组已可运行。
