# 区块流式调度：饱和短路、有界派发、有界候选暂存

四份补丁各自从固定 MIT 历史源码派生，**不叠加、未接入完整游戏**。
固定 [Starling 97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0)；
本轮针对 streaming.rs 的调度循环及其 pinned 支持模块，完整引擎、依赖和内容
仍需许可审核。源码哈希与许可/第三方通知核验由 prepare.py 完成。
实际源码片段配合自写世界/工作提交替代进行测试，无上游完整实现、资源或游戏 APK。

## 1. 队列饱和时不做无用检查（优先集成候选）

光照或网格的 room 为 0 时，保持失效区块清理、移出视距、等待状态和重排语义，
仅跳过不可能派发的 readiness、距离计算、候选 push。
正 room 仍原样选取。9 对 x86-64 交错合成测试中，1,024 个脏区块列 × 48 次，
饱和阶段线程 CPU 配对中位 **−87.70%**，交替饱和 **−52.23%**，均 9/9 对更快。主代理在 CPU 6 另做 7 对复测：饱和 −87.68%，交替 −47.16%，均 7/7；正 room +5.24%（3/7 对更快），不宣称开放路径加速（saturation/root-repeat）。
光照就绪检查 49,152→0，距离计算 97,488→0；初始空的两个候选 Vec
容量共 40,960→0 B，已有高水位不回收，混合/开放时仍可达原容量。
1,920 个差分调度周期及独立 QA 的 1,152 个状态转换通过，AArch64 测试对象构建。
并非帧耗时或电量。正 room 的算法操作数量相同，不声称其加速。
详见 [复现与结果](saturation/README.md)。

## 2. 区段预算纠偏（严限额及整列软限额，独立候选）

原实现以 `workers * 32 - meshing.len() - upload_backlog` 定义剩余 section 任务数，
但 nearest_first 按**列**截断，再派发每列的全部脏 section。两个候选分别：

- 严格候选逐 section 扣减，保留未派发的 dirty mask 后缀，下一次按当时位置重新选取。
- 整列软预算候选达到预算时停止下一列，已经开始的列完整派发；
  正 room 时最多多出 255 个 section，避免了特定连续低 section 编辑导致同列高处饿死。

两个 worker、128 ready 列、每列 24 section、初始 64 任务名额、模拟每轮工作完成：

| 指标 | 原版 | 严格 | 整列软预算 |
|---|---:|---:|---:|
| 首轮派发 | 1,536 | 64 | 72 |
| 首轮构造区域 | 64 | 3 | 3 |
| 最终完成 section | 3,072 | 3,072 | 3,072 |
| 模拟排空轮数 | 2 | 48 | 43 |
| 全程构造区域次数 | 128 | 160 | 128 |

独立 QA 32×256 脏位、room=32：首轮提交从 8,192 限至 32（严格）或 256（软），
最终全部完成。连续低位重修且 room=1：严格策略可推迟高位任意多轮，整列策略避免这个特例，
但 room=1 且 256 section 可派发 256 个，不能说它严格限制总任务。
独立审查 13,312 个有序前缀/保留对照通过；每策略另 800 个开发对照和 1,152 个独立 QA 状态转换，
三版均已构建 AArch64 测试对象。

**限制：**这是每次新增派发数量，不是所有在途任务或物理内存。
最新 key 可能仅 1 个、旧版本 128 个任务仍未释放。在服务压力下等待更久也可能延迟可见内容；
保留基线，优先试验整列软预算的可见覆盖长尾。严格策略仅作为压力候选。
详见 [预算报告与反例](section-budget/README.md)。

## 3. 限制候选 Vec 的新增长（压力策略候选）

按完整 tuple 选取 top-k。周期性保留前 k 名、记住第 k 名上界，拒绝不能进入前 k 的后续值；
最终仍使用原排序。候选元素数受 `max(32, 2k)` 阈值约束，不释放已持有容量，
不包括用于清理的 columns snapshot，也不改 section 派发预算。
16,384 个随机 mesh 候选、k=32 的独立选择段合成 13 对 CPU/容量测试：
新 Vec 容量 786,432→3,072 B、CPU 配对中位 −75.78%（13/13）。
随机 light k=8 容量 262,144→512 B、CPU −65.96%。逆序 mesh 输入 **+101.17%**，
256 候选 k=32 +28.24%；较旧的 1.5 MiB 高水位不下降。因此只作为有回退的压力试验。另一个 7 轮敏感性探针，放宽缓存系数至 4/8，逆序仍分别 +56.41%/+71.75%，额外占 6/12 KiB；不建议仅调整常数就启用（topk/tuning）。
每版开发 10,800 个全排序对照及 AArch64 测试对象通过；
独立 QA 2,304 对照（2,091,392 个 tuple 插入）和 1,152 个状态转换，
独立审查另 63,520 个多重集/完整排序对照。详见 [实现/数据](topk/README.md)。

## 复现

Python 3、GNU patch、Rust 1.97；AArch64 需要目标 rust-std。
只获取七份源码/许可文本，下载内容不执行。也可附加
`--offline-source /path/to/source-files-by-basename` 从本地已核验副本准备。
各补丁直接从基线产生，保持独立。
```sh
python3 prepare.py --output /tmp/stream-input
P=/tmp/stream-input
T="$P/topk/crates/horizon-client-render/src"
python3 saturation/run.py "$P/base" --output /tmp/saturation-results
python3 section-budget/probe.py "$P/base"
python3 topk/run.py "$P/base" --output /tmp/topk-results
python3 qa/replay.py "$P/base/streaming.rs" "$P/saturation.rs" "$P/section-budget.rs" "$P/base/bounded.rs" "$P/base/section_mask.rs" --soft "$P/column-budget.rs" --topk "$T/streaming.rs" "$T/streaming/bounded.rs"
python3 review/check_dispatch.py "$P/base/streaming.rs" "$P/section-budget.rs" "$P/base/section_mask.rs" "$P/base/bounded.rs" --soft "$P/column-budget.rs"
python3 review/check_topk.py "$T/streaming/bounded.rs"
```

本轮只有逻辑任务、保留标志、合成 CPU 时间和向量容量证据。没有实际线程执行网格生成、
GPU、真机整合包、Android PSS、功耗或温度数据。后续依照
[全指标验收基准](../../docs/quality-gates.md)，特别是同画质持续 P99、视野覆盖时间、
过期任务字节、低/高内存压力下的稳定性和玩法正确性。不能把四份独立选择的收益相加。
