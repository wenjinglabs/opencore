# OpenBridge ISA（实验模块）

本目录提供一个独立的双向机器码翻译原型。它把一个完整的 x86-64 System V 叶函数转换成 AArch64 AAPCS64 叶函数，也支持反向转换。输入和输出均为小端机器码。它只返回字节，不执行用户提交的代码。

## 与主项目的边界

- 模块有自己的 Cargo 工作区、锁文件和测试，没有第三方 Rust 依赖。默认 Gradle 构建、原 Rust 工作区和发布清单均未引用它。
- 仅可选的 `bridge/` 适配层依赖现有 `openbridge-api`。它通过 `BridgeModule` 挂载，使用独立的 `isa.translate` 能力，卸载时注销。Rust 核心和 CLI 可以单独使用。
- 原有游戏进程、启动参数和桥接 API 不变。现阶段没有新增游戏 JVM 请求入口，也没有发布 Android DEX 或动态库。以后接入宿主时，可单独评审加载、分发与回退策略。
- 整个模块可通过撤销引入它的单个提交移除。从本目录运行时，Cargo 产物放在父项目已忽略的 `build/cargo/`。如果从仓库根目录通过 `--manifest-path` 指定本模块，请同时设置 `CARGO_TARGET_DIR` 或在撤销前清理模块的 `target/`。

## 快速验证

从仓库根目录进入本模块，使用稳定版 Rust 和 Cargo。

```sh
cd openbridge-isa
cargo test --locked --offline
cargo build --locked --offline --release
printf '4889f84801f0c3\n' | build/cargo/release/openbridge-isa x64
# 0000018bc0035fd6
printf '0000018bc0035fd6\n' | build/cargo/release/openbridge-isa arm64
# 4889f84801f0c3
```

参数表示**源架构**。以上示例计算两数之和。每行输入一个函数的十六进制字节串，出错时以非零状态退出并报告行号。使用库可直接调用 `translate_into(Isa::X64, input, output)` 或 `translate_into(Isa::Arm64, input, output)`。C 接口见 `include/openbridge_isa.h`。

## 支持范围

函数签名固定为 `uint64_t f(uint64_t x, uint64_t y)`，只有返回值可观察。所有运算按 64 位截断，按顺序更新 x，y 保持不变。

| 约定 | x86-64 | AArch64 |
| --- | --- | --- |
| 开头 | 必须为 `mov rax, rdi`（48 89 f8） | x0 已保存 x |
| 运算 | 以 RAX 为累加器，RSI 为 y | 以 X0 为累加器，X1 为 y |
| 二元运算 | ADD、SUB、XOR、IMUL、AND、OR | ADD、SUB、EOR、MUL、AND、ORR |
| 右循环移位 | ROR，立即数 0 至 63 | ROR，立即数 0 至 63 |
| 结尾 | RET（c3） | RET X30 |

只接受源码中列出的编码，允许零个运算。右移一位在 x86-64 上输出短编码。缺少返回、提前返回、尾随数据及不支持的编码都会报错。暂不支持访存、条件分支、调用、SIMD、标志位依赖、Windows ABI、任意 ELF/PE 加载或 JIT。较大的 x64 函数转换后可能超过反向翻译的输入上限。

## 内存与性能边界

单次输入最多 4096 字节，8192 字节的输出缓冲区足以容纳所有支持的结果。核心先验证整段输入并计算长度，再写入调用方缓冲区，失败时原缓冲区保持不变。这样做多一次解码，省去了指令列表、回滚缓存和全局状态。

`tests/allocation.rs` 统计当前线程在成功与失败样例中调用 Rust 堆分配器的次数。统计范围仅限翻译核心。CLI、JNI 和 JVM 的内存、生成代码的执行速度及游戏帧率需要分别测量。

## 可选验证

在包含原 `openbridge-api` 的仓库中，设置 `JAVA_HOME` 指向 JDK 21，安装 C 编译器后运行以下命令。

```sh
bash bridge/test.sh
```

测试会把模块和宿主分开编译，用独立类加载器挂载模块。宿主收到的处理器类型为 `BiFunction<Integer, byte[], byte[]>`。第一个参数为 ELF 机器类型（62 表示 x86-64，183 表示 AArch64），第二个参数为单个函数的机器码。返回值是新分配的 Java 字节数组。JNI 在栈上预留 4 KiB 输入和 8 KiB 输出空间，先复制输入再调用 Rust，防止 Java 数组在两次扫描之间变化。

测试经过真实 JNI 与 Rust 静态库，检查双向翻译、错误输入、卸载和重新挂载，并确认已有处理器保持不变。Android 的 DEX 加载、ART 和真机行为另需验证。

如需交叉验证，先完成 release 构建，再准备 Python 3 和 Zig 0.14.1。可通过环境变量 `ZIG` 指定可执行文件。

```sh
python3 validation/build.py --translator build/cargo/release/openbridge-isa
```

脚本用汇编器生成每个方向各 96 个已知函数，从本地测试 ELF 提取函数，逐字节核对翻译结果。核对成功后，脚本把测试函数链接到两个静态 Linux 程序。可在匹配的 Linux 主机直接执行对应程序，或提供 QEMU 和匹配的 Linux 内核。

```sh
python3 validation/run_linux.py validation/build/check-arm64 --kernel "$ARM64_KERNEL"
python3 validation/run_linux.py validation/build/check-x64 --kernel "$X64_KERNEL"
```

Apple Silicon 上可为 ARM64 命令追加 `--hvf`。每个程序对每个函数使用 64 组边界输入和 10000 组确定性伪随机输入，比较 C 参考结果、目标汇编和翻译结果。预期两个程序都输出 `comparisons=966144`、相同的指纹和 `PASS`。这些检查用于验证语义，在模拟环境里测得的速度不能代表真机。
