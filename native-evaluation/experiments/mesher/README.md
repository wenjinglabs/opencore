# 近地形网格热点：独立 Rust 对照实验

固定 Starling MIT 历史源码树 `97dd36553a67cbd7af3038603464f7725b9efaa0`。
这里仅提供独立候选补丁、复现实验与原始数据，不随产品默认启用；
不包含游戏、素材、整引擎编译产物。目标为 ARM64 安卓，但本轮执行
数据来自 x86-64 云端，AArch64 Android 仅目标文件编译验证。

| 路径 | 代表性配对结果 | 暂不启用的原因 |
|---|---|---|
| [边界补样](padding/README.md) | 混合区段仅中心加载，CPU 40.58→16.77 μs/次，配对下降 57.13%（12/12） | 全邻区对照有波动，短样本曾退化 18.1% |
| [可见面绘制范围](sides/README.md) | 密集混合材质 133.97→26.92 ns/次，配对下降 79.64%（24/24） | 单材质过滤 fallback 配对退化 11.96% |
| [网格压缩中间记录](packing/README.md) | 4096 可打包四边形，冷布局申请量 208→96 KiB，减少 53.85%；线程留存 112→0 KiB | 后半溢出冷样本退化 22.7%；反复拒绝可能每轮申请 96 KiB |

三个候选是分别基于同一个原版的实验，不可把提升百分比相加。内存
为计数申请量而非整进程 PSS、GPU 显存或真实手机 RSS。上述 CPU
为局部函数，不是帧率、功耗或游戏总性能。准确采样、原有光照、
材质范围回调顺序及顶点位模式必须保持。没有降低画质或跳过玩法。
首选下一阶段在 ARM64 引入真实场景分布、分支路径计数及同画质
持续帧时间，评估回退路径、分配抖动与热稳定性后再决定采用。

## 独立验证

开发 harness 的细节、固定输入哈希和编译命令见各子目录。
独立 QA 使用实际提取的原版和候选 Rust 函数另行编译：
- 边界补样 9,216 组，逐项比较 73,728,000 个方块 ID、完整光照字节及中心 scratch。
- 绘制范围 3,065,360 个输入结果逐项对照；另有 6,553,600 个任意端点回调顺序反例。
- 压缩 49,344 次布局输出逐 word 比较、451,444 个编码 quad 逐字段对照。

提供固定快照文本后，可以从本目录复现独立 oracle：

```sh
export RUSTC=/path/to/rustc
python3 qa/check_padding.py /path/to/flat-padding-inputs padding
python3 qa/check_sides.py /path/to/sides.rs sides/sides.patch
python3 qa/review_raw_ends.py /path/to/sides.rs sides/sides.patch "$RUSTC"
python3 qa/check_packed.py /path/to/packed.rs /path/to/mesher.rs packing/compact-staging.patch
```

## 第四条：[独立内存回收候选](idle/README.md)

原共享 worker 池的 `Source::idle(worker)` 并不总在指定物理线程调用：
静默源回收会由活跃线程枚举逻辑 worker ID。不能在那里直接释放 TLS。
仅在物理线程实际等待超时调用独立 hook。双线程各两轮测试中，
4,096 四边形的每线程缓存容量 593,920 B 清零，恢复后的几何与打包结果一致；
退出世界后若已无注册源，仍须另设生命周期覆盖。此机制还需要重新
测量休眠后网格重建的内存申请与卡顿，且不能和删除同一 TLS 的压缩
候选重复计入收益。
