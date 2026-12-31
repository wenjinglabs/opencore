# Starling Rust 区块存储：无资源复现实验

这是 Android 单 Rust 引擎选型的一次模块实验，不是游戏发行包或可运行的 Android 客户端。不包含 Minecraft、整合包、贴图、音频、用户存档、JVM、GPU 后端或第三方二进制。没有修改远端仓库。场景完全用编写的整数数据生成，不能测 FPS、启动耗时或可玩性。

## 上游与边界

固定 [starling-client/starling@97dd365](https://github.com/starling-client/starling/tree/97dd36553a67cbd7af3038603464f7725b9efaa0)，**只**用该提交两个模块，不能对后续许可版本或其他组件作相同授权假设。两文件分别是 `crates/horizon-core/src/paletted.rs` 与 `storage.rs`；仓库 MIT LICENSE 为 Ludovic Marie and the Horizon contributors，保留 LICENSE、THIRD_PARTY_NOTICES.md。不是将完整引擎重新许可。

## 复现

需要 Rust/Cargo 1.97.0（或经验证兼容的 Rust）、Python 3 和系统 patch。仅第一次需要取 4 个具名官方文本；之后测试和基准完全离线。准备器对固定 commit 的 Git blob ID 逐项校验，不运行下载脚本或完整上游工作区构建。若完全离线，请先从同一版本把这 4 个原始 UTF-8 文本按原路径放到 `upstream/` 并运行 `python3 prepare.py --offline`。准备器拒绝覆盖内容不符的源码。仓库层不会载入 crate 市场依赖。

```sh
python3 prepare.py
cargo test --manifest-path harness/Cargo.toml --release --offline --locked
cargo run --manifest-path harness/Cargo.toml --release --offline --locked
for d in candidate dense-candidate prefix-candidate; do
  cargo test --manifest-path "$d/Cargo.toml" --release --offline --locked
  cargo run --manifest-path "$d/Cargo.toml" --release --offline --locked --features count-allocs
  cargo run --manifest-path "$d/Cargo.toml" --release --offline --locked
done
# Linux 64位主机可把最后一条的同一构建基准改为线程 CPU 时间：
cargo run --manifest-path prefix-candidate/Cargo.toml --release --offline --locked --features thread-cpu
python3 summarize.py prefix-candidate/cpu.csv
```

`cargo test` 默认运行模块19个测试，略过上游3个微基准和1个 daily 测试。读 bench.rs 可了解每个回合具体输入及顺序，不用接入官方资产。

## 三个独立补丁（互不叠加）

* **candidate/uniform.patch：仅作对照。** 所有值相等时直接构造单值区块。4096格全同值时，两次计共16,400 B临时请求变成零；末格才不同的情况容易读两遍。Linux 线程 CPU 时间的11对试验中，同值方向一致，而末格异常的候选中位用时多约17%。不以混合或全同值结果推断整包速度。
* **prefix-candidate/prefix.patch：优先复测。** 头两格不同走原路径；头相同就找到第一个不同的格子，一旦证实同值整段即可直接产生该段的0号索引。后续继续原始调色板顺序规则。全同值直接构造，不建索引 Vec。保留原始 palette_ids 的完整入口，不改变 pack 可接受的输入。候选验证涵盖位置0、末尾和中间的单格异常。
* **dense-candidate/dense.patch：不作为默认。** 将线程暂存表从按绝对状态编号索引的 u32 改成对本区段编号范围相对索引的 u16，且只在长度不超过65,535、值均小于65,536时使用。容量按跨度的二次幂增长，最高128 KiB/工作线程；增长后不主动收缩。高位但编号连续的32种合成状态，其他独立实验中四个工作线程同时存活、区块释放后，保留请求字节2,080,032→256。宽分布达不到这个比例，超范围沿用哈希路径。某些 host CPU 基准会变慢，先测真机分布、代价和线程数。

## 读数字时

`harness` 轮转创建96个合成 section，维持32个槽位。逐格核对期望值和读取 API；测同一工作集上的逐格和连续16格读取。这里的 slot 与 section 不是32个完整区块，不含渲染、光照、实体或保存文件。

`alloc.log` 是独立开启计数分配器后，构建/读取标记/drop 整个section的逻辑请求；不含预先生成的输入，也不含arena碎片、系统页或 RSS。分配计数预热过 TLS；不要把剩余的 TLS 当作每次额外分配。高水位及释放后保留量必须在新线程或新进程单独测。`harness` 的 heap_bytes 与 ring_slots 更窄，连临时构建量和 TLS 也不计。

`time.csv`（若附）为墙上时间，`cpu.csv` 为 Linux 单线程实际 CPU 时间，两者均使用默认系统分配器；每行一个 A/B 对的纳秒、并非单次构建。每组11个交错顺序的对，预热后输入相同；uniform 与 prefix 每次通道512次构建，dense每次256。`mix25` 的四种输入各25%（同值、末格异常、棋盘、512状态），非真实整合包统计。主机为 x86_64，云环境噪声存在、异质负载与编译器内联布局都可改变微基准。AArch64 Android 目标静态编译也不能替代真机 CPU/内存/温控和同路线录制。
