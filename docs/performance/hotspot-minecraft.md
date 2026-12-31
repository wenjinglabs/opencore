# Minecraft Java Edition / Android：从当前 Core 追到 OpenJDK 21 HotSpot

**判断：先优化启动中已被采到的 Java 工作，再调 JVM。** 一条路负责尽快显示标题；另一条路负责进入世界后在手机功耗上限内稳住帧和 tick。启动更快不等于长期更快。以下是可核对的源码和一个已复现的 JVM 对照，不是已测得的 ARM FPS 或竞品结论。

### 0. 确认比较的是哪个 VM

Core 的 ARM64 发布版通过宿主配置的清单安装外部 JRE 17/21/25；并非把同一版 HotSpot 编译进 AAR。[运行包边界、文档内 ARM64 包指纹](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/docs/ARCHITECTURE.md#L367-L376)。例如文档中 JRE21 的 bin-arm64.tar.xz 是 4,839,876 B、SHA256 016041814ae5daa81e5243878874cf9844d80b4fb505cbc1bfc32ec9296187bb；它不是整个 JRE 的单一哈希。**没有从该快照建立“这个 ARM 包的 libjvm 就来自某个精确 OpenJDK 提交”的证据。** 对照的 OpenJDK 标签是 jdk-21.0.13.1-ga，指向下列 7a7090bd；与已有 x86_64 游戏采样报告的 Java 版本相符，但不等于手机 port 的源码。发布方后续应给每个 ABI/运行包标清 OpenJDK commit+补丁集、构建参数/裁剪模块、libjvm Build ID、lib/modules 与二进制包指纹。试验机另外记录 VM 版本/架构、内核页大小、温控档与选定配置；只记录白名单字段，**不要导出整条游戏命令行或所有系统属性**。

### 1. 优先级最高：已观测的实际工作 vs 微观热点

[TVE 7.28，MC 1.21.8 / Fabric 0.16.14，一次诊断启动](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/docs/benchmarks/startup-profile.md#L7-L38)。已预置内容，x86_64 模拟器中 Core 暖准备 22 ms；这次无 Fabric 重映射输出，重新映射用了 5.34 s。另一段 10.069 s 主线程里 Mixin 转换 2.918 s，转换前字节码读/预处理 0.973 s，尚未独立计时 5.365 s，静态初始化是其中一部分。109 次 GC 暂停仅与这个区间重叠 0.314 s，不能和前述独占区间相加。分开测进程冷启动下的“首次映射、已有映射但无转换缓存、有暖缓存”，不能把 5.34 s 全算成第二次启动的收益，更不可据此声称手机性能。

[MixinReuse 原实现](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/opencore-optimizer/src/main/java/io/opencore/optimizer/MixinReuse.java#L26-L85)：每次查内置 coprocessor 的名字索引，都从运行时 Class 反射解析并解封 Field；ClassValue 可只缓存成功的 **Field 元数据**，命中后仍读取当前对象/当前映射，扩展或反射异常走完整解析。不缓存 name→“一定不修改”：运行中可变、类加载器不同。收益上界是命中时省掉的反射，不是整个 2.918 s。

### 2. ARM 特性与 JIT：让已有的测量系统工作

- 上游 Linux/AArch64 [从 getauxval(AT_HWCAP/HWCAP2) 读取指令特性](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/os_cpu/linux_aarch64/vm_version_linux_aarch64.cpp#L105-L143)，[按 CPU 微架构处理数组比较/内存操作](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/cpu/aarch64/vm_version_aarch64.cpp#L133-L205)，[CRC/LSE](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/cpu/aarch64/vm_version_aarch64.cpp#L251-L288)、[SVE/SVE2 及有效向量长度](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/cpu/aarch64/vm_version_aarch64.cpp#L452-L480)。arm64-v8a 不等于手机一定支持 SVE2；没有特性和吞吐证据时不强开 VM flag，也不把 Rust 路径和 HotSpot 路径的 intrinsic 混为一谈。对 Minecraft 的直接策略是先减少重复解析、拷贝、反射和跨 JNI 小调用，再评估已定位热点是否适合批处理/向量化。
- upstream [0→C1（记录类型/次数）→C2 的分层状态与负载下的分岔](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/compiler/compilationPolicy.cpp#L980-L1012)，[编译队列和代码缓存压力影响门槛](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/compiler/compilationPolicy.cpp#L305-L322)，[OSR：运行中的热循环也能升级](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/compiler/compilationPolicy.cpp#L1105-L1169)。一次性 Mixin 初始化与重复 mesh/tick 负载不同；不要统一提前编所有类、禁 C2 或把原生 ARM 当翻译器运行。Core 的 [翻译器解释执行保护](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/native/jvm_launcher.c#L637-L660) 不是原生 ARM 常态。
- [Core PERFORMANCE 当前固定 CICompilerCount=2](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/opencore/src/main/java/io/opencore/core/Optimizer.kt#L63-L89)。可以减少和渲染、区块线程抢核，也可能使 C2 队列积压，延长世界预热。首个单变量试验：同一 PERFORMANCE 的其余参数原样，仅比较显式 2 和 VM 自选，冷启动/进世界后两阶段分别测，先看实生效的编译线程及负载；若自选本来就是 2，不构成有效 A/B。C1/C2 线程数不是 Minecraft 全部并发度。
- [代码缓存预留 vs 分段](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/code/codeCache.cpp#L369-L398)：reserved 是虚拟地址空间，不等于当下 PSS，盲减 ReservedCodeCacheSize 可能使 warm C2 代码无处可写。观察 CodeHeap 使用量/已提交量、满缓存错误、各阶段 PSS/热态帧；没有证据不改。
- CDS 不是预编译游戏，也不等价于持久化 Mixin 的任意输出。自定义加载器和转换器的归档资格需逐项验证。上游[动态归档](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/cds/dynamicArchive.cpp#L331-L349)明确把 AllowArchivingWithJavaAgent 构建的归档标成仅测试。先检查普通系统类归档是否存在且命中，不在用户游戏上启用该试验选项。JDK 构建/类路径/模组/agent 变更时不要复用来历不明的归档。

### 3. GC / 本地内存：一个可重复的可用性反例

- [Core 的真实参数矩阵](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/opencore/src/main/java/io/opencore/core/Optimizer.kt#L66-L112)：ARM BALANCED 选择 G1、并行引用处理和 50 ms 目标；PERFORMANCE 为 G1/40 ms、关闭显式 GC、两个编译线程。暂停目标不是帧截止时间或实测一定暂停 50 ms。另有[小堆 G1 策略](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/rust/opencore-launch-prepare/src/memory.rs#L98-L181)，仅特定配置生效，向宿主显式设置让路。48/96 MiB 的 MaxNewSize 是上界，不是写死整个新生代；[G1 young sizer 如何计算上界](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/gc/g1/g1YoungGenSizer.cpp#L53-L99)。重包在高分配率下，要对照同一总堆下“保持原年轻代上界”与“只撤此项”，看 GC 总 CPU、暂停、老年代占量/晋升、内存峰值、卡顿；不直接给所有手机更大堆。不要用切换整个 profile 代替单变量。
- **指向当前配置的源码反例**：[OpenJDK java.nio.Bits.reserveMemory](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/java.base/share/classes/java/nio/Bits.java#L109-L178) 初次直接缓冲分配无法预留后，先等待已经开始的引用处理，再请求一次 System.gc()，仍不足会退避重试，最终可能抛 Direct buffer OOM。禁用显式 GC 会影响这个恢复机会，不能只理解为“挡住模组乱调 GC”。本次 **Linux x86_64 Debian OpenJDK 21.0.13.1+2** 进程，G1、Xms=Xmx=96 MiB、MaxDirectMemorySize=4 MiB，顺序创建后丢弃 12 个 1 MiB ByteBuffer.allocateDirect，不人为唤起 GC。ABBA 两次允许显式 GC 结果都是 12/12；两次禁用都是成功 4 个，第 5 个 OOM。严格说这是 **刻意缩低直接内存预算后的机制复现**，不是 Android 游戏发生过该错误、不是速度测量，也不代表 LWJGL 的每个原生分配都经过 NIO Bits。若移除 PERFORMANCE 默认的禁用，仍允许宿主显式开启；也要测爱调 System.gc() 的模组有无长暂停与 P99 倒退，不为此切换所有档位。
- 上游 [GC 集合由构建开关决定，未包含的收集器会被拒绝](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/gc/shared/gcConfig.cpp#L64-L98)；[JDK21 分代 ZGC 的开启方式及目标](https://openjdk.org/jeps/439)。JDK 21 不等于 Android pack 一定有 ZGC。低内存手机尤其不能从服务端直接套参数；只有查明实际 pack 支持，且实测是 GC 而非 GPU/区块工作造成长尾时，才拿独立进程/独立会话做等内存预算比较，保留超内存/温控回退。不要在一次启动中混用 G1 专用参数和备选 GC。

### 4. 最小可落地验证顺序

1. 基线文件锁定同一整合包、Java与运行包指纹、世界快照、模拟/渲染距离、分辨率/帧限、渲染器与选项。进程冷且两套独立同等内容缓存；缓存状态不能被 A/B 串污染。主输出为无侵入性能跑，深入诊断另跑，避免逐方法/逐帧打印造成伪回归。
2. 先缓存 Mixin 元数据：只测读取反射这条支路，再回实际整包测启动到标题/世界，并比较类转换产物与失败回退。对 GC/编译选项分别做独立 A/B，不叠加；固定路线区分已有区块与新生成区块，以免把世界生成波动归给 VM。
3. 真机以随机交错 AB/BA 配对、每组先做至少 5 对试跑，控制起始热状态/供电而不锁死 CPU；记录后段稳定 10 分钟的 present 帧时间 P50/P95/P99、集成服务器 tick 分布/超过 50 ms 的比例、进程峰值 PSS、最大温控/是否降频、崩溃/OOM/渲染错误。如果区间仍跨零或两种热状态方向相反，追加配对或报告不确定，不能宣称通用最优。统计相邻帧不能当独立采样；比较的是每轮/每对。
4. [Core 已有 HeapReporter](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/opencore-optimizer/src/main/java/io/opencore/optimizer/HeapReporter.java#L26-L59)：每 10s 采一条聚合、缺少 management 可跳过。它不提供暂停 P99、native PSS 或 direct memory 峰值；诊断应在 probe 验证可用后分别采 GC/safepoint 事件、NIO direct pool、进程/Graphics PSS、Android 帧呈现时间，不支持就标缺测。无 UI 的 JDK 进程能证实分配机制和 GC 行为；专用服务器能测世界 tick，但二者不能证明 Android 客户端 FPS。

### 5. 对反例做了第二组试验：允许显式 GC ≠ 强制每次停完整堆

同台 JDK、同一 G1/96 MiB Java 堆/4 MiB NIO direct 上限，另开干净进程，仅将显式请求改为并发：`-XX:-DisableExplicitGC -XX:+ExplicitGCInvokesConcurrent` 三次都完成同样 12/12，每次 GC 日志出现两个由 System.gc 发起的并发周期启动。为把“是否回收直接缓冲”与“调用时发生何种暂停”区分，第二个独立样例活持 64 个 128 KiB Java byte[]（共 8 MiB），仅调用一次 System.gc。这里只验证机制，不比较手机速度：

| 固定 G1，其余相同 | 单次请求的 GC 日志（每档独立重复 2 次） |
|---|---|
| 允许显式 GC，关闭 ExplicitGCInvokesConcurrent | 每次记录一个 Pause Full (System.gc()) |
| 允许显式 GC，开启 ExplicitGCInvokesConcurrent | 每次为 Pause Young (Concurrent Start)、Concurrent Mark Cycle、Pause Remark、Pause Cleanup，没有这次请求触发的 Pause Full |
| DisableExplicitGC 开启 | 两次均没有触发收集事件 |

[JVM_GC 开关决定是否把请求交给当前收集器](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/prims/jvm.cpp#L446-L453)；[G1 如何选择并发请求](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/gc/g1/g1CollectedHeap.cpp#L1718-L1734)；[完成时唤醒等待 System.gc 的线程](https://github.com/openjdk/jdk21u/blob/7a7090bd432d6e8b4e6106593957513a84e7add4/src/hotspot/share/gc/g1/g1CollectedHeap.cpp#L1784-L1792)。**并发不等于无 STW，也不保证调用 System.gc 的游戏线程立即返回。** 若模组主动频繁请求、或 direct 分配恰在渲染线程，需同时看调用耗时/帧截止、整合包里的 GC cause 与系统内存。几百 KiB 的微型程序验证不了谁的热态帧更好，且需要保留宿主明确覆盖。推荐顺序：暂不改内置默认；给确有直接内存压力的宿主可用现有 `-XX:-DisableExplicitGC` 覆盖 PERFORMANCE 默认，若 A/B 比较并发，再显式加 `-XX:+ExplicitGCInvokesConcurrent`，只对实际支持本选项的 G1 构建试。两个 compiler 线程在整个对照中保持一致，另开一组比较 VM 自选 vs 2；有真实收益、防抖不劣、内存及温控无回归时才固化。最小程序和复现命令保存在 [scripts/benchmarks/jvm-direct-memory](../../scripts/benchmarks/jvm-direct-memory/)，仅验证机制，不运行 Minecraft。[宿主 GC 事件日志](evidence/g1-explicit-gc-host.txt)。

**统一分段，避免把 VM 外的等待计进 JIT。** 记录 Core plan、surface-ready、JNI_CreateJavaVM 返回、premain、首个 remap 完成、标题可交互、世界已可操作与持续帧这些边界；统一单调时间，主线程与后台时间可重叠。Core 的 [surface 等待](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/native/jvm_launcher.c#L594-L619) 在宽度非正时最多 20 次 20 ms 休眠（名义上限 400 ms，调度可延迟，非固定成本）；[编译目标/原生翻译桥识别](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/native/jvm_launcher.c#L242-L254) 与[注入的保护](https://github.com/wenjinglabs/opencore/blob/f1f2e50abe6928e752032b90ab928fe4345c284b/native/jvm_launcher.c#L621-L660)可能令 AArch64 翻译进程走 -Xint 并关闭隐式空引用检查/块清零等；原生 x86_64 不走这段。不要删除这些可靠性保护或从 CPU 标签推算 JIT 模式，记录实际生效模式。ARM 手机、x86 模拟器原生 JVM、翻译 JVM 分开比较。
