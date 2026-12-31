# 首个真实 Rust 区块存储切片

基于已核对的历史 Starling MIT 固定提交 97dd36553a67cbd7af3038603464f7725b9efaa0；
只取两个相互依赖的 std-only 源模块，未取整个引擎或游戏素材。
许可和第三方说明由准备器在临时本地保留。补丁与自有测试在本目录，
不包含上游模块原文、APK 或二进制。所有候选均独立对照原版，非叠加。
本实验不能替代真实游戏与真机 GPU/内存测试。

## 原版实际能力

已在宿主 Linux x86_64 执行 16×16×16 section 的原生存储、set/get、
连续行读取、轮换生成/释放、wire 和磁盘序列化回读。上游原版已有
调色板、位打包与均一 section 无索引词，不能把这些当我们的新优化。

32 个活跃 section、96 个创建/轮换（合成 1/4/64/512 种状态分布），
逐格 oracle 与逐格/连续行累加一致。活跃 section 自报 owned-heap 高点
115,456 B，另有 1,792 B 容器槽；同格数平坦 u32 payload 524,288 B。
这只是比较不同表示的容器 payload/容量（排除暂存、分配器、全客户端
和 GPU），不是相对某个游戏实测的 RSS 降幅。

## 三个独立实验证据

| 候选 | 结果 | 决策 |
|---|---|---|
| uniform：先判整个 section 是否同值 | 4096 格同值，2 次/16,400 B 临时堆请求 → 0；末格异常可能多扫，线程 CPU 反而慢约17%。 | 对照实验，不默认使用。 |
| prefix：同值前缀只扫描一次，复用已知索引 | 同值仍无分配，Linux 11 对×2 批次的同值构建线程 CPU −74.7% / −76.7%，两轮均11/11 对更快；末格异常对照 −16.9% / −20.9%。两轮 25% 同值混合 −21.0% / +0.9%，且首格异常可能变慢。 | **首选下一步在真实分布复测**；保留其它形状 gate，尚未接入完整引擎。 |
| dense：相对编号跨度的 u16 暂存表，幂次桶有界 | 四个 worker 同时活着、丢弃 section 后，高位连续32 ID 保留请求 bytes 2,080,032 → 256；跨0..65535的宽稀疏样本 1,082,880 → 524,288；越过一次宽跨度后每 worker 仍会留128 KiB。CPU 高簇慢约23%、512-state 慢约20%，有取舍。 | **不默认合入**；有内存压力策略的候选实验。 |

高编号状态输入是合成数据，不是实际 TVE 分布；定时计数分开做，分配器
报告是请求/保留逻辑字节，不是 RSS。绝不能把三个独立候选的收益相加。
所有原始 [墙钟/线程 CPU 数据及复现](dev62/README.zh-CN.md) 与独立 QA
[原始记录](qa/logs/) 随报告保留。

## 正确性门

- 主机 Rust 1.97.0 下实际跑原上游常规测试 + 独立参考/边界（各版本
  最终 23/23 常规通过；四项默认忽略，另单独跑 daily 1/1）。
- 原版与候选逐格、编辑返回旧值、wire bits/palette/words、保存
  bits/palette/data、解码逐字节/逐格对照；包含首、末、中部单异值、
  4096格/64格、高低偏移编号、超 u16 边界、连续线程清表。
- 独立 reviewer 48 个前后编辑差分、367 个 palette ID 差分；QA 62 个
  场景差分（最终脚本全部变体）。见 [独立审查](review62/REVIEW.md)。
- Rust AArch64 Android 目标 rlib 对象生成，readelf 识别 AArch64。
  不代表已链接完整引擎、已安装 APK 或在手机跑过。

## 复现

准备程序只取锁定 URL 的 LICENSE、THIRD_PARTY_NOTICES.md、
paletted.rs、storage.rs 四个文本并验证 Git blob；默认可下载这四个
文本。若完全离线，把准确文件从本地授权源码放到 dev62/upstream，
使用以下命令。不需要游戏资源、JAR、音频、账号或 Cargo 远程依赖：

```sh
cd native-evaluation/experiments/palette
python3 -B dev62/prepare.py --offline
bash qa/prepare-inputs.sh
ANDROID_RLIB=1 bash qa/run.sh  # 需 aarch64-linux-android 的 Rust std
bash review62/reproduce.sh
```

不需要 ARM 目标时去掉 ANDROID_RLIB。宿主基准调用见
[dev62/README.zh-CN.md](dev62/README.zh-CN.md)。所有生成的上游代码、
测试对象和目标目录均不应提交。每个工作线程待优化表的实际分布、温控、
帧时、GPU/CPU 阶段与整机 PSS 必须在真实游戏入口另行测量。
