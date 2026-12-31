# 面向 Minecraft Java 手机版的跨层性能路线

基准源码：OpenCore `f1f2e50`。目标不是跑出一个最高 FPS 数字，而是在
同样内容、画质、帧率上限与内存预算下：启动更快，进世界/区块加载更少卡顿，
长时间运行不因 GC、GPU 阻塞或温度造成掉帧。这里明确区分架构能力、上游
源码行为、OpenCore 当前路径、宿主实验证据和真正 ARM64 手机数据。

## 三层源码逐项分析

- [ARM64 指令、内存顺序、CPU 调度与 Core 热路径](arm64-minecraft.md)：
  NEON 基线、CRC/LSE/FP16/DotProd/SVE2 运行时能力、已有 LDAR/STLR、
  GLFW/SDL 尺寸锁、JNI/像素/温控。
- [OpenJDK 21 HotSpot：C1/C2/JIT、GC、直接内存和代码缓存](hotspot-minecraft.md)：
  精确上游提交、外部 Android runtime pack 的 provenance 边界、已有真实
  启动诊断，及 G1 显式 GC 直接缓冲区复现。
- [渲染器源码：Krypton、MobileGlues、Mesa Zink/Turnip](renderer-minecraft.md)：
  已锁定的公开源码版本/相邻参考版、VBO 镜像/索引转换、shader、移动 GPU
  tile memory、实际呈现和提交的区别。

## 本轮实际改动及优先级

| 优先级 | 路径 | 操作 / 证据 | 约束 |
|---|---|---|---|
| P0 | GLFW poll/swap、SDL、GL4ES 回调、启动尺寸 | 一个同代宽高快照替代两个独立锁。旧实现可产生混轴尺寸；新查询一次锁。Linux 并发/回调测试与 API29 ARM64 交叉链通过，[详情](../benchmarks/surface-size-host.md)。 | 保留引用、回退、缩放和 callback 语义；不是帧率提升。 |
| P0 | Mixin 启动缓存的反射热路径 | 用 ClassValue 缓存成功 Field 元数据，仍读活对象和成员；7,998 个合成事务首次调用壁钟中位 −22.9%、线程 CPU −22.3%、线程分配 −53.6%，[详情](../benchmarks/mixin-field-lookup-host.md)。 | 合成宿主实验；不跳过首次 hash、权限检查或未识别类的解析，不宣称整包等比例加速。 |
| P0 诊断 | 原生 VM 模式和真实启动时间线 | 检查是否走 native bridge 保护及 -Xint；分开 surface 等待、VM 创建、main、首个成功 EGL 提交和标题。 | 未删兼容保护；不把待 Surface 等待错误算到 JIT。 |
| P1 | GPU/CPU 真实区块热点 | Krypton 在真 VBO 分支可能双写 CPU 镜像与 GLES；先统计两类上传/镜像消费及区块卡顿，然后只实验已证明没有消费方的 buffer。MobileGlues 已复用 staging，Turnip 已有按历史/带宽的 tile 自适应。 | 实际 renderer/驱动/包版本身份须先证实。不得全局删镜像或更改绘制顺序。 |
| P1 | JVM 分配、GC、JIT 调度 | 直接内存预算机制在宿主复现：默认允许显式 GC 可回收；禁用会使样例 OOM；G1 显式并发另行实测。 | 保留现有 profile 默认和宿主覆盖；真机一次只改一项，比较真实工作量及帧尾延迟。 |
| P2 | 可能的连续像素/数据转换 | 先比真实解码与缓存校验、恢复的端到端成本；批量接口优先于手写 SIMD。 | 只有确定热点且逐像素一致才做 ISA specialization，始终保留 CPU 能力回退。 |

模组图扫描在同一真实 TVE 7.28 的 release 宿主测试为 36 ms 首次无
hint、1.85 ms 热缓存，前一轮两种候选均未合入；[数据](../benchmarks/the-vanilla-experience-7.28-optimized-cold.md)。
继续盲目追求冷图扫描几毫秒、强开指令、固定 CPU 频率或全局 JVM 激进
参数，不是提高整个游戏性能的最短路线。

## 通用最优路径决策协议

1. 记录实际加载的 JRE、renderer、GPU/driver 指纹、有效 VM 模式/标志、
   分辨率/Hz 和固定整合包/世界/路径；存在 fallback 就记录实际选择。
2. 统一单调时钟。在同一 launch id 下记录请求、Surface ready/超时、
   JNI_CreateJavaVM begin/end、Java main、首次非 pbuffer 主窗口成功 EGL
   提交、屏幕 present（若确实有对应层）以及 independently verified
   title/world 语义点。后台/主线程区间可能重叠；不能盲加所有跨度。
3. 先分冷起动映射/转换、热重启、已有区块路线、新地形生成和 10–20 分钟
   温稳。采主线程/渲染线程 CPU、GC pause/cause、direct 内存/PSS、GPU
   等待、present 帧间隔和 tick；不可得的指标记未知。
4. 只针对 dominant phase 做小 A/B，固定其余条件；交错两组顺序、每个
   设备至少五对试验，记录 P50/P95/P99、慢帧和热回退。若重复结果不清楚，
   先保留可靠 baseline。无图像差异、无卡顿/内存/热量劣化才保留。
5. 对可逆工作量（如区块/上传预算），沿用现有 WorkAdvisor 的 baseline →
   trial → control → rollback 原则。对 JIT/renderer 的全局启动参数则
   在启动边界选择，不在每帧热切换；禁止以降低用户画质冒充纯性能收益。

没有获准的完整游戏安装/真机 GPU 时，可以离线验证源码、字节码、逻辑、
跨 ABI 编译和合成基准；不能宣称手机实际 FPS 或比 FCL 快多少。
