# 地形渲染器：空闲区间、扩容和内存压力机制

三份候选均是同一固定 MIT 历史源码的**独立补丁**，未集成完整引擎、未叠加，
未运行真机或实际 GPU。执行的是真实 Rust 分配器源码的一部分或整个文件，加自写逻辑
缓冲替代；计时是合成 CPU 路径，容量是逻辑字节，不代表实际物理显存、Android PSS、
帧率、功耗、温度或整合包兼容。

源码固定为 [Starling 97dd365](https://github.com/starling-client/starling/blob/97dd36553a67cbd7af3038603464f7725b9efaa0/crates/horizon-client-render/src/gfx/arena.rs)，
SHA-256 `347cb49837831c0ff1b62d3fc4d76aa3069144ac3ec945c906598aca6c284d47`。
根 MIT 许可和第三方通知在准备步骤同时核验，当前范围仅为 arena.rs；完整引擎、
依赖、内容和新版许可仍需单独确认。不包含上游全文件、游戏资源、模组或构建产物。

## A. 空闲区间失败上界（优先后续集成试验）

按地址 first-fit 的搜索失败时，记录此次请求的大小减一作为最长空闲区间的保守上界。
对于随后大于上界的请求不再遍历 BTreeMap；释放合并会抬高上界，
大批量释放会使上界失效。不会改变布局、分配结果、内容或回收顺序。
宿主结构体每页增加 8 B，不增加每个空闲区间的字段。

15 对交错 x86-64 Rust release 合成线程 CPU 测试：20 页流式分配/释放耗时配对中位
**−45.84%**（15/15 对更快），256 碎片重复失败 −99.34%（构造极端样例）；
密集首次命中 +8.68%、批量释放后降序失败 +7.46%、空页失败 +7.69%，
所以不能承诺无回归。主代理另在 CPU 6 做 7 对复测，流式 −33.87%（7/7）、密集首次命中 +14.59%；结果存于 freelist/root-repeat。20 页合成流中访问区间数 1,654,691 → 190,763（−88.5%）。另一个 2,048 个 32 操作窗口的固定合成流，搜索访问条目 P99 3,302 → 410（−87.6%）；不是帧时间 P99。
开发六项测试/320,000 步位图对照；独立 QA 的 49 组对照逐行相同，
包含 49,152 步随机操作；独立审查 82,746 步。Android AArch64 静态目标文件通过。
保留基线，待代表性真机完整帧、不同碎片率和实际功耗数据再决定默认。

- [实现、重现、原始数据](freelist/README.md)
- [32 操作搜索工作量长尾](freelist/tails/README.md)
- [独立审查](review/FREELIST-REVIEW.md)

## B. 跳过不能满足当前请求的扩容（实验，不默认）

已有页都无法放下时，仅在实际扩容量 + 连续空闲尾部 ≥ 请求量时扩容。
在 24 MiB 旧页、32 MiB 上限、0.5 MiB 尾部、10 MiB 请求的构造例中，
记录几何复制 24 → 0 MiB，逻辑页容量 42 → 34 MiB。
19 个完整源码 mock 场景、38 组独立回放（含 32,895 次流式逻辑分配）。
8 条周期传送合成轨迹有 4 条减少复制、4 条持平；另外 16 条常规/混合轨迹记录相同。

**反例**：24 MiB 满页后请求 32 MiB、8 MiB，虽然避免 24 MiB 复制，
最终页容量从 64 增至 88 MiB；另一序列累计复制反而从 16 增至 24 MiB。
单次最优不等于全局最优。保留为有回退方案的策略试验，
不宣称省显存或更高 FPS。两个版本生成 AArch64 静态 mock 对象。

- [实现与模拟结果](growth/README.md)
- [独立审查与内存资源账目](review/ARENA-REVIEW.md)

## C. 显式压力下暂停保留空闲缓冲（接口候选，未接入系统信号）

保留现有 `bytes()` 口径，新增 `spare_bytes()` 统计逻辑备用几何缓冲。
压力开启时由 API 交还已有 spare 给调用方，经现有 Graveyard/回收流程交接，
同时阻止 trim/clear 留下新 spare 和 prewarm 主动建 spare。
解除压力不立刻预热；不触及活动页、不强制等待设备、不提前销毁。
默认保持原行为。独立 QA 38 组默认行为逐字段一致，另 4 组确认压力后的回收交接。
独立审查 1,195,740 次状态转换；两个版本静态 AArch64 mock 对象通过。

32 帧重复清空 4 MiB 页的构造例：总新建逻辑字节 4 → 128 MiB，
按模拟在途/退休引用计的峰值 4 → 16 MiB，结束备用 4 → 0 MiB。
这表明永久关掉缓存并不等于低内存。需要真实压力信号、持续时间/低水位/冷却期、
缓存命中与分配长尾数据后才设置策略。不将移出备用计数当成释放物理显存。

- [接口、逻辑测试及反例](spare/README.md)
- [独立审查](review/SPARE-REVIEW.md)

## 离线复现

Python 3、GNU patch、Rust 1.97；Android 静态编译需要对应 rust-std。
准备时只获取三份明确的 UTF-8 文本；也可提供精确固定源码、LICENSE 及
THIRD_PARTY_NOTICES.md（均按 basename 放在独立目录）：

```sh
python3 prepare.py --output /tmp/arena-input
# 离线：附加 --offline-source /path/to/three-pinned-files
P=/tmp/arena-input
python3 growth/source_probe.py "$P/arena.rs" --license "$P/LICENSE" --notices "$P/THIRD_PARTY_NOTICES.md" --output /tmp/arena-growth-results
python3 freelist/run.py "$P/arena.rs" --out /tmp/arena-freelist-results
python3 spare/probe.py "$P/arena.rs" "$P/spare.rs" --license "$P/LICENSE" --notices "$P/THIRD_PARTY_NOTICES.md"
python3 qa/replay.py "$P/arena.rs" "$P/growth.rs" --candidate-sha a4e83f80aedfa959de9973e6770a7b62813288f14eb8cc53f2bf1914d908ade0
python3 qa/freelist_qa.py "$P/arena.rs" "$P/freelist.rs"
python3 qa/spare_qa.py "$P/arena.rs" "$P/spare.rs"
python3 review/check_freelist.py "$P/arena.rs" "$P/freelist.rs"
python3 review/check_spare.py "$P/spare.rs"
```

主代理从重新准备的固定源码复现了 growth 和 spare 的完整 mock、AArch64 静态编译、三项独立 QA CSV 以及两项独立审查输出；与归档结果一致。不要把独立候选的收益相加。当前优先级：A 做集成试验，C 接入经过测量的压力信号后试验，
B 保留实验；不直接接入未经许可审核的完整引擎。验收依照
[全指标基准门槛](../../docs/quality-gates.md)。
