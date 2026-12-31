# 过期网格工作、锁外释放与队列诊断

本轮六份**独立**补丁以固定的 [Starling 97dd365](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/streaming.rs)
历史 MIT 源码为基础。均非完整引擎集成、不是可安装 APK；不得把多个候选叠加
或将合成工作计数/时间当作真实网格、GPU、整机内存、帧时间、发热或功耗。
准备脚本核验 streaming.rs、queue_census.rs、LICENSE、THIRD_PARTY_NOTICES.md 四份固定文本。
只针对明确路径做许可检查，未清理整仓依赖/游戏素材许可。

## 1. 过期网格任务清理（3 种候选，均实验）

已被新 epoch 取代的 Mesh 在真实 Done::Meshed 接收路径必然被拒绝。
V1 按替换批次扫描 heap，移出还未被 worker 取走的旧 Mesh；V2 先检查是否存在
待淘汰项，无匹配不重新 heapify，并在本地远区段失效时增加清理入口。
V3 累计被替换提交的“债务”，普通 sweep 需达到 8 及 ceil(queue.len/8)，
reload 或本地实际 epoch 移除强制 sweep。V3 普通扫描的输入项总量与替换数有关，
不是过期任务数/最大年龄/真实字节上界。未达到阈值的旧任务仍可运行。
只改仍在排队的 Mesh，不改已取走的任务、完成消息、Save/Free 或其他类型优先级。

匹配的合成调度回放（不执行真实网格计算）：

| 场景 / 逻辑指标 | 原版 | V1 | V2 | V3 |
|---|---:|---:|---:|---:|
| 512 次同一区段提交，无 pop：模拟 worker 接到 Mesh | 512 | 1 | 1 | 8 |
| 同场景触发扫描 | 0 | 511 | 511 | 63 |
| 128 波 × 96 个脏 section、每波 15 次 pop：模拟 Mesh dispatch | 12,288 | 2,001 | 2,001 | 2,001 |
| 同场景批次后峰值排队 Mesh 实例 | 10,383 | 96 | 96 | 96 |
| 同场景批次后不同外层 region Arc 逻辑身份 | 649 | 6 | 6 | 6 |
| 深队列 4,096 无关任务 + 64 次同 key：Mesh dispatch | 64 | 1 | 1 | 64 |

16 轮交错旋转主机 CPU 配对：脏波场景 V1/V2/V3 分别 −18.82%/−30.15%/−29.44%；
深队列 V1/V2 +781.95%/+458.54%（均 0/16 更快）；V3 此场景无扫描，但仍执行 63 个过期版本。
V3 浅混合 +39.39%；阈值不是普遍最优。候选清除任务仍可能在协调线程析构大对象，
锁外不等于无延迟。新 optional sweep 在 reload/local 额外引入 mutex poison panic 入口，
产品集成前须使非关键清理在 poison 时安全退出并重新验证。
开发各 2,560 个排序/重排/失效对照、四版 AArch64 静态测试对象；
独立 QA 与审查补足真实 pop/epoch 接收/强制门限和反例。
先验证 V3 在真实工作负载是否值得，V1/V2 是敏感性参照，不设默认。
详见 [实现/数据](stale/README.md)。

## 2. 退出或远程卸载时把析构移出队列锁（2 种独立候选）

退出：先发布仅 Save 的 heap，释放互斥锁，再在原调用线程销毁被取消载荷；
卸载：保持原按列匹配语义/Save+Free 保留，混合匹配时只为较小的一侧新建临时 Vec，
无匹配不改 heap；同样锁外析构。没有取消已取走的工作，也未修改存档内容。
独立双线程屏障验证：故意阻塞一个被取消任务的析构时，活跃竞争线程在候选版能取走原存档任务，
基线拿不到锁。退出的 notify_all 此时两版都尚未执行，**不保证睡眠线程提前醒来或存档落盘**。

- 退出拥有自有载荷的合成场景：9 配对持锁耗时 −97.99%，调用总耗时反而 +26.53%。
  384 组对照共 60,305 个取消析构、23,455 个保存条目。
- 卸载 512 个任务/32 KiB 假载荷的重载合成：7 配对持锁区间 −86.77%（7/7），
  总耗时 −13.12%（4/7）；轻载、4096 项半匹配反而持锁 +39.68%、总耗时 +55.12%。
  2,048 组对照，57,108 个解除的析构都移到锁外，89,980 个保留项顺序一致。

两者都通过独立排序/状态回放及 Android AArch64 测试目标文件构建。
发布队列后可能有旧载荷和新开始的工作同时占内存；不能声称更低真实内存。
在锁竞争确实是瓶颈的设备轨迹中才做集成试验，并监测 P99 和总耗时。
[退出](abort/README.md) · [卸载](unload/README.md)

## 3. 按需队列诊断（独立候选）

新增 try_mesh_queue_snapshot，不改变原 QueueCensus：仍在 heap 的 Mesh 实例数、
唯一区段 key 数、过期 epoch 数、不同外层 region Arc 身份数；持锁时快照 ID，
聚合排序在锁外，忙锁返回 None；无每任务插入/执行额外统计。
128 同 key 的共享快照构造例：128 个任务、1 key、127 过期、1 region。
开发 2,048 个种子快照、120,380 个 Mesh；独立 QA 512 个、独立审查 4,096 个。
不额外持有 Arc，调用需临时向量和持锁 O(Q) 扫描；不要每帧采样，
忙时返回缺失也会造成采样偏差。无真实字节、物理驻留或在途/完成/上传统计。
先监测真实队列结构，再选择清理阈值。详见 [诊断](census/README.md)。

## 验证和复现

原始结果、三种过期清理 + 退出/卸载/诊断分别的源补丁、独立 QA、第二层审查。
base/V1/V2/unload 各 49,152 步独立状态对照和 129 卸载比例；V3 285 个门限及 16,384 次工作流对照；
退出 256 组独立测试；另有真实二线程屏障。审查 16,384 个 heap 快照/版本，
512 个退出组合/版本，2,048 个卸载/版本，V3 450 门限和 census 4,096 身份对照。
这些是源码切片配逻辑替代与部分可控线程顺序，不是完整游戏任意线程调度、
磁盘持久化或故障恢复保证。

```sh
python3 prepare.py --output /tmp/queue-input
# 离线：附加 --offline-source /path/to/four-pinned-files-by-basename
P=/tmp/queue-input
python3 stale/probe.py "$P/base" --out /tmp/prune-results
python3 abort/run.py "$P/base" --output /tmp/abort-results
python3 unload/run.py "$P/base" --output /tmp/unload-results
python3 census/probe.py "$P/base"
python3 qa/check_queue.py "$P/base/streaming.rs" "$P/prune.rs" --preflight "$P/preflight.rs" --unload "$P/unload.rs"
python3 qa/check_abort.py "$P/base/streaming.rs" "$P/abort.rs"
python3 qa/check_debt.py "$P/debt.rs"
python3 qa/check_census.py "$P/census.rs"
python3 review/check_variants.py "$P/base/streaming.rs" "$P/debt.rs" "$P/census.rs"
```

真机前置条件和 A/B 方法见 [Android 构建/测试计划](../../docs/android-ab-plan.md)；
目前仅静态 AArch64 对象，并没有生成可安装 APK。若完整引擎依赖、合法游戏输入、
云端磁盘/RAM/工具链受限，优先制作不含任何游戏素材的原生测试 APK，
其结果仍不等同实际游戏。[质量门槛](../../docs/quality-gates.md) 保持同画质、功耗量测预检、
正确性及峰值内存要求。不能将独立机制的收益相加。
