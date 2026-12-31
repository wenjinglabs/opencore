# 原生区块机制第 2 轮：快路径与内存上界

目标：Android ARM64 单 Rust 游戏引擎、高性能、低内存。本实验继续使用
[历史 Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0)
逐项审核过的 paletted.rs / storage.rs，保持原 MIT、第三方声明和源文件哈希。
不读取游戏、 mod JAR、素材或受后续许可限制的源码；不发布外部游戏代码
全量快照。本目录是补丁与合成、可复跑的真实核心模块测试，不是 APK 或已
确认运行的整合包。所有优化以整合包体验、存档和网络语义正确为门槛。

## 两条独立机制（不可叠加计收益）

### A. 自适应区段构造：首选进入下一轮引擎级验证

最终源码 SHA-256 c210feed7461f2a05e3bc1db62df4fea947584e0518b7549883ceca1785fbad1。
[原始模块构造实验与复现](global/NOTES.md)；[最终补丁](global/global.patch)。

1. 全同状态直接构造；多格同值前缀已判等，则复用该前缀的零 ID。
2. 局部块调色板支持 256 项、生物群系支持 8 项。构造时用 u8 临时索引；
   第 257/9 个不同值出现，放弃已证明无用的中间调色板/索引，清理已触碰
   的密集查询槽，直接将原状态通过原位存储写函数打包为全局格式。
   不跳过原有状态比特处理，也不声称每次只需读取 257 个格。
3. 仅对内部已验证范围的局部 u8 索引，每个字一次折叠生成。不要无条件
   对全局状态/外部数据套此快速路径。
4. 保存时仍需要完整规范化调色板。早期共享泛型实现使保存测试部分退化；
   最终版将构造辅助函数隔离，原 palette_ids、build、pack/读取代码逐字节
   未改，scope 脚本核验整个模块可恢复到原始字节。运行时仍保留旧的
   dense TLS，因此不是去掉所有线程暂存。

Linux x86_64 / Rust1.97，opt3、codegen-units 1。开发 Agent CPU6，15
个交错对，每样本 960 次方块构造或 32768 次 biome 构造，线程 CPU 时间；
下列变化为 [各配对比例中位数](global/repeat-summary.csv)，不是 FPS：

| 合成构造输入 | CPU 变化 | 更快组数 |
|---|---:|---:|
| 全同 4096 格 | −73.1% | 15/15 |
| 局部 32 状态 | −30.4% | 15/15 |
| 全局 4096 不同状态 | −62.2% | 15/15 |
| 稀疏 512 状态 | −74.7% | 15/15 |
| 最后一格才有 257th 状态（此前 256 循环） | −1.6% | 8/15 |
| 15 类等权混合构造 | −48.2% | 15/15 |

独立于时间的预热 TLS 分配计数：全同构造请求峰值 16,400→0 B，
dense4096 43,696→10,928 B，sparse512 32,288→12,064 B，
local32 19,248→6,960 B。独立 QA 在新进程、宽范围的 4096 唯一状态
构造峰值 143,392→16,384 B（最终位存储仍然存在），此场景不是等同于
上述热分配样本。冷高位小调色板仍能保留旧 TLS，不能推断整机内存。

### B. 有界非驻留 scratch：只作为内存压力实验，不默认打开

最终 SHA-256 edc0e84cc181db218f08b8c0d782c0ec107f25c41fca284f57f0490ab24ecb19。
[方法、原始数据、取舍](scratch/README.md)；[最终补丁](scratch/scratch-v3.patch)。

在小调色板沿用最初线性扫描后，尝试相对连续 1024-ID 窗和按完整
u32 键确认的稀疏索引。窗口失配时保留已有 palette 与 first-occurrence
顺序，从未消费输入继续；限制探测次数，必要时根据跨度分配一次性相对
u16 表（最多 128 KiB）或普通 HashMap。两个小表在顺序 helper 的栈上，
ARM64 静态生成约 2.4 KiB 的 helper+caller 帧，不是线程总栈上限，
不计在请求堆内存里。没有持久 TLS 表；当表不足时临时堆峰值仍能上升。

4 个同时存活的工作线程，各自构造并释放一个 4096 格区段：

| 输入 | 原版保留的请求堆（四线程） | Scratch V3 |
|---|---:|---:|
| 同 32 个高位连续 ID | 2,080,032 B | 0 B |
| 跨 0..65535 的稀疏 32 ID | 1,082,368 B | 0 B |
| 4096 连续唯一 ID | 65,536 B | 0 B |
| 多轮高低位移位 | 2,080,032 B | 0 B |

这些不是 RSS/PSS；栈、allocator arena 和系统页不计。独立冷构造高位
32 场景的请求峰值 539,256→19,248 B，broad512 386,672→34,816 B。
但 V3 的低位冲突64、513离散值的合成构造分别约 +127%、+111% CPU；
后者在热起点的额外峰值也可由 36,864 增至 150,530 B。
因此仅研发低内存分支，不应以少数平均值把它部署成默认，下一步处理
冲突/临界条件并从真实区段分布确定策略。它与 A 是分别与原版对照，不合并。

## 独立流式、保存回归及门槛

[自编流式 benchmark](streaming/stream.rs) 使用同一套 128 个合成输入，
每组轮转 1024 次构造（128×8），最多 32 个 section 驻留并间歇 set/get，
配对前逐格、编辑后 wire、pack 内容校验。没有光照、GPU、全世界访问或
文件 I/O。每场景 13 个反复交错对，同 Linux x86_64 CPU0，分别记录 wall
和 thread CPU。下表为各 cohort 的 CPU **绝对时间中位数**，而不是上述
各配对比例中位数；每组独立批次，绝对基线随宿主负载而变化。

| 场景 | A 原版→候选 ms | 变化 / 快组 | B 原版→候选 ms | 变化 / 快组 |
|---|---:|---:|---:|---:|
| 同值/层状为主（terrain） | 75.602→60.525 | −19.9%, 10/13 | 61.888→64.866 | +4.8%, 5/13 |
| modded_mixed | 113.789→84.689 | −25.6%, 12/13 | 161.985→150.461 | −7.1%, 9/13 |
| sparse_and_late | 179.012→148.591 | −17.0%, 12/13 | 242.602→219.225 | −9.6%, 10/13 |

每组 checksum 和最终活跃容器 owned-heap 相同；优化针对构造/暂存，
不是改变驻留内容或压缩质量。三个人造 cohort 不是实际 Minecraft 或
TVE 分布。[A 原始行](streaming/stream-global2.csv)；[B 原始行](streaming/stream-scratch.csv)。

[独立 pack-only benchmark](streaming/save.rs) 对已驻留的 section 打包，
每次256个，然后 [A 第二轮](streaming/save-global2-repeat.csv) 加长到
1024个。早期泛型候选保存高位32 +28% 被撤销；冻结 A 保存源保留原算法。
首次仍有 checker2、unique4096 12–18% 中位时间波动；加长后两个分别
−6.0%、+1.5%（配对比例中位 +2.1%、−0.9%，6/13、7/13），未体现稳定
的总体保存退化或收益。low32/broad32 中位仍约+13%/+12%，配对中位
+4.1%/−2.0%；无足够证据宣称保存无回归。B unique4096 首轮 +13.8%、
5/13 快，且持久 TLS 换成每次重建临时表。时间门槛必须包括真机自动存档、
加载、线程数和温稳状态；A 只优先下一轮引擎级验证，B 不默认。

## 正确性、复现和下一道 GPU 机制

原版和两个最终候选：19个上游+4个独立常规用例，以及单独1个上游 daily，
均通过；3个性能测试不计正确性。独立差分每个最终候选 5,456 个生成及
异常盘索引案例、8 个错误长度、62 个既有差分和408个阈值/碰撞/回退样例
（5,934个），逐格/编辑/网络表示/存档表示相等。已各自生成 AArch64
Android ELF 目标对象（不含完整引擎的链接、手机执行）。原始 QA 日志与
可复跑测试位于 [qa/](qa/)，[独立代码审查](review/MECHANISM-REVIEW.md)。

[下一道 renderer arena 机制](review/ARENA-GROWTH-NOTE.md)：现有页没有
足够大的空洞时，扩容只有「新增容量 + 原页连续空闲尾部 ≥ 申请大小」才
有机会成功；否则先扩容并复制旧 GPU buffer、随后另开页是无用的增长。
独立小模型穷举 701,607 cases，0 mismatch（见
[模型](review/arena_growth_model.py)和[原始输出](review/arena_growth_model.out)）。
只做源码/数学模型，没有修改真实 renderer。下一次先统计 live/spare/
in-flight/retired bytes 和真实命中、帧时，再小范围改变 GPU 调度；这与
32 MiB 单页增长软上限不是一回事。

### 复跑（仅两个已审核的上游文本和合成数据）

```sh
# 从本目录开始，先在上一轮准备好严格锁定的四个文本
python3 -B ../dev62/prepare.py --offline
python3 -B prepare.py --out /tmp/oc-mech2
python3 -B qa/run_qa.py --baseline /tmp/oc-mech2/base --candidate /tmp/oc-mech2/global \
  --tests ../qa/tests --out /tmp/oc-qa-global \
  --candidate-sha256 c210feed7461f2a05e3bc1db62df4fea947584e0518b7549883ceca1785fbad1
python3 -B qa/run_qa.py --baseline /tmp/oc-mech2/base --candidate /tmp/oc-mech2/scratch \
  --tests ../qa/tests --out /tmp/oc-qa-scratch \
  --candidate-sha256 edc0e84cc181db218f08b8c0d782c0ec107f25c41fca284f57f0490ab24ecb19
CPU=0 sh streaming/reproduce.sh /tmp/oc-mech2 /tmp/oc-mech-stream
python3 -B review/arena_growth_model.py
```

若未准备源文件，可让上一轮准备器按固定哈希取四份官方源/许可文本；
不要运行整个上游游戏的资源准备。需 Rust1.97，QA 包含 AArch64 Android
std 目标与 readelf。输出目录都需新建，源文件与生成物不提交。

交付前从本目录重新准备两份补丁，校验生成源 SHA 后独立重跑两组 QA，
均退出0并核对 AArch64 ELF、23+1 和三类差分计数；原始存档路径的有
限重复计时记录保留。增长模型也本地重跑，输出与原始结果完全一致。
