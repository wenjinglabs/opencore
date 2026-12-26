# OpenBridge ISA（实验模块）

本目录提供一个独立的双向机器码翻译原型，支持 x86-64 System V 和 AArch64 AAPCS64 之间的标量叶函数与单层数组循环。输入和输出均为小端机器码。它只返回字节，不执行用户提交的代码。

## 与主项目的边界

- 模块有自己的 Cargo 工作区、锁文件和测试，没有第三方 Rust 依赖。默认 Gradle 构建、原 Rust 工作区和发布清单均未引用它。
- 仅可选的 `bridge/` 适配层依赖现有 `openbridge-api`。`IsaModule` 和 `ArrayModule` 分别注册 `isa.translate` 和 `isa.translate.array`，可单独挂载和注销。Rust 核心和 CLI 可以单独使用。
- 原有游戏进程、启动参数和桥接 API 不变。现阶段没有新增游戏 JVM 请求入口，也没有发布 Android DEX 或动态库。以后接入宿主时，可单独评审加载、分发与回退策略。
- 撤销第三版的提交即可回到第二版。如需移除整个模块，按时间倒序撤销本模块的全部提交。从本目录运行时，Cargo 产物放在父项目已忽略的 `build/cargo/`。如果从仓库根目录通过 `--manifest-path` 指定本模块，请同时设置 `CARGO_TARGET_DIR` 或在撤销前清理模块的 `target/`。

## 快速验证

从仓库根目录进入本模块，使用 Rust 1.88 或更新的稳定版和 Cargo。

```sh
cd openbridge-isa
cargo test --locked --offline
cargo build --locked --offline --release
printf '4889f84801f0c3\n' | build/cargo/release/openbridge-isa x64
# 0000018bc0035fd6
printf '0000018bc0035fd6\n' | build/cargo/release/openbridge-isa arm64
# 4889f84801f0c3
```

下面的函数在 x 不等于 0 时返回 x + y，否则返回 0。翻译器会把 `TEST + JZ` 合并成 `CBZ`，重算跳过 ADD 所需的字节数。

```sh
printf '4889f84885c074034801f0c3\n' | build/cargo/release/openbridge-isa x64
# 400000b40000018bc0035fd6
```

参数表示**源架构**。每行输入一个函数的十六进制字节串，出错时以非零状态退出并报告行号。使用库可直接调用 `translate_into(Isa::X64, input, output)` 或 `translate_into(Isa::Arm64, input, output)`。C 接口见 `include/openbridge_isa.h`。

## 两种调用约定

参数表示源架构。单次调用中两个架构使用相同的函数签名。显式选择接口，避免把整数参数误当指针。

| 调用方式 | 标量 | 数组循环 |
| --- | --- | --- |
| Rust | `translate_into` | `translate_array_into` |
| C | `ob_isa_translate` | `ob_isa_translate_array` |
| CLI | `x64` 或 `arm64` | `x64-array` 或 `arm64-array` |
| OpenBridge | `isa.translate` | `isa.translate.array` |

两个接口都只接受函数的**机器码字节**。只有在外部系统调用生成的代码时才传入实际的函数参数。

## 数组循环

```c
uint64_t f(uint64_t *data, size_t count, uint64_t seed);
```

下面的函数把 `seed` 与数组前 `count` 个元素相加，结果按 64 位截断。两条命令依次翻译和回译。

```sh
printf '4889d04885f6740f488b0f4801c84883c70848ffce75f1c3\n' | build/cargo/release/openbridge-isa x64-array
# e30302aac10000b4040040f96300048b00200091210400f181ffff54e00303aac0035fd6
printf 'e30302aac10000b4040040f96300048b00200091210400f181ffff54e00303aac0035fd6\n' | build/cargo/release/openbridge-isa arm64-array
# 4889d04885f6740f488b0f4801c84883c70848ffce75f1c3
```

- 每个函数只能有一个循环。入口检查 `count` 是否为零，零长度时直接返回 `seed`，允许空指针。非零时每轮只能读写当前 64 位元素，随后前进 8 字节。翻译器检查计数器更新、退出目标和回跳目标。
- 循环体支持加载、写回、寄存器移动、加减乘、按位与或异或、常量循环右移和三倍运算。支持部分 x64 下标寻址和 ARM64 后索引写回形式。完整编码范围见 `src/array/`。不能处理任意偏移、嵌套循环、循环体内其他分支、向量指令或函数调用。
- 常规形式用 RAX 或 X3 保存累加器，RDX 或 X2 保留初始值。ARM64 编译器还可能直接用 X2 累加。每轮读取临时寄存器前都必须先写入。ARM64 转 x64 时从后向前检查临时值的使用区间，让不同时存活的值复用 RCX、R8 至 R11。五个槽位不足时返回 `RegisterPressure`，不向调用方栈或数组借用空间。
- 调用生成代码的一方必须提供至少 `count` 个有效且对齐的元素，写回时还需保证可写。翻译器没有数组分配长度信息，无法替调用方检测虚假的 `count`。不要把机器码翻译当成执行沙箱。

## 标量函数

函数签名固定为 `uint64_t f(uint64_t x, uint64_t y)`，只有返回值可观察。所有运算按 64 位截断，累加器保存当前的 x，y 保持不变。

| 约定 | x86-64 | AArch64 |
| --- | --- | --- |
| 常规开头 | `mov rax, rdi`（48 89 f8） | x0 已保存 x |
| 运算 | 以 RAX 为累加器，RSI 为 y | 以 X0 为累加器，X1 为 y |
| 二元运算 | ADD、SUB、XOR、IMUL、AND、OR | ADD、SUB、EOR、MUL、AND、ORR |
| 右循环移位 | ROR，立即数 0 至 63 | ROR，立即数 0 至 63 |
| 赋值 | MOV RAX, RSI | MOV X0, X1 |
| 比较后跳转 | CMP RAX, RSI 紧接 Jcc | CMP X0, X1 紧接 B.cond |
| 判零后跳转 | TEST RAX, RAX 紧接 JZ 或 JNZ | CBZ 或 CBNZ X0 |
| 无条件跳转 | JMP rel8 或 rel32 | B |
| 结尾 | RET（c3） | RET X30 |

### 条件与跳转

支持等于、不等于、有符号和无符号的大小比较，共十种条件。所有分支只能跳向本函数内后续操作的开头或最终返回指令。比较和使用标志位的跳转构成不可拆分的操作。跳入比较的第二条指令、跳入其他指令内部、跳到函数外、自跳以及向后跳转都会报错。即使某段代码会被 JMP 跳过，翻译器也会验证它。

翻译器从末尾向前计算各位置到函数末尾的目标代码长度，因而在处理外层跳转时已经知道内层跳转的宽度。x64 输出会在目标距离不超过 127 字节时选择短跳转，超过时用 rel32。ARM64 输出按分支指令自身的位置重算以字为单位的位移。

### 编译器生成的条件选择

入口处还支持若干连续的条件选择指令组合，包括 x64 的 CMOVcc 与 AArch64 的 CSEL、CNEG。它们可表示取最小值、最大值、按条件保留 x 或返回 0、x 为零时取 y，以及绝对值。绝对值按无符号幅值返回，最小有符号 64 位数的结果为 `1 << 63`。具体编码见 `src/entry.rs`。不同编译器和优化参数可能产生不支持的寄存器分配或编码。

只接受源码中列出的编码。缺少返回、提前返回、尾随数据及未知指令都会报错。标量接口不支持循环、访存、调用、SIMD、跨操作传递标志位、Windows ABI、任意 ELF/PE 加载或 JIT。较大函数的输出可能超过反向翻译的输入上限。

## 内存与性能边界

单次输入最多 4096 字节。输出缓冲区上限由 8192 字节提高到 9216 字节，因为一条 4 字节 CBZ 可以展开为 9 字节的 TEST 和条件跳转。旧调用方提供较小的缓冲区仍然有效，空间不足时收到错误。所有路径都在确认输入与容量后才向调用方写入，失败时原缓冲区保持不变。

常规直线运算不需要跳转表。处理分支或条件选择时，长度不超过 128 字节的输入使用 256 字节的临时表，更长的输入使用 8 KiB 的临时表。数组接口也按同一输入阈值使用单独的操作列表，最多占 256 字节或 8 KiB。两种临时表均位于栈上，不跨调用保留。表的大小不代表整个进程的内存占用。

`tests/allocation.rs` 在当前线程统计 Rust 翻译期间的堆分配调用，覆盖直线运算、条件选择、长短分支、数组寄存器分配、容量不足及截断输入。可用以下命令测量翻译本身的耗时。每组报告 9 次计时的中位数，不执行生成的代码，也不包括 CLI 解析、JNI 及 JVM 启动成本。

```sh
cargo run --offline --locked --release --example bench
```

## 可选验证

在包含原 `openbridge-api` 的仓库中，设置 `JAVA_HOME` 指向 JDK 21，安装 C 编译器后运行以下命令。

```sh
bash bridge/test.sh
```

测试会把模块和宿主分开编译，用独立类加载器挂载模块。宿主收到的处理器类型为 `BiFunction<Integer, byte[], byte[]>`。第一个参数为 ELF 机器类型（62 表示 x86-64，183 表示 AArch64），第二个参数为单个函数的机器码。返回值是新分配的 Java 字节数组。JNI 在栈上预留 4 KiB 输入和 9 KiB 输出空间，先复制输入再调用 Rust，防止 Java 数组在两次扫描之间变化。

测试在同一个模块类加载器里加载两个入口，共用一份 JNI 动态库。它检查真实 JNI 双向翻译、错误输入、接口隔离、卸载和重新挂载，并确认已有处理器保持不变。Android 的 DEX 加载、ART 和真机行为另需验证。

如需交叉验证，先完成 release 构建，再准备 Python 3 和 Zig 0.14.1。可通过环境变量 `ZIG` 指定可执行文件。

```sh
python3 validation/build.py --translator build/cargo/release/openbridge-isa
```

脚本为每个架构生成 128 个汇编函数，并用 Zig 0.14.1 的 C 编译器以 `-O2` 编译 `compiler_cases.c` 中的 8 个函数。脚本仅从这些本地测试 ELF 提取函数，与另一架构独立生成的机器码逐字节核对。核对成功后，脚本把测试函数链接到两个静态 Linux 程序。可在匹配的 Linux 主机直接执行对应程序，或提供 QEMU 和匹配的 Linux 内核。

```sh
python3 validation/run_linux.py validation/build/check-arm64 --kernel "$ARM64_KERNEL"
python3 validation/run_linux.py validation/build/check-x64 --kernel "$X64_KERNEL"
```

Apple Silicon 上可为 ARM64 命令追加 `--hvf`。每个程序对每个函数使用 64 组边界输入和 10000 组确定性伪随机输入，比较 C 参考结果、目标汇编和翻译结果。预期两个程序都输出 `comparisons=1368704 fingerprint=d8de7b2267f525a8` 和 `PASS`。这些检查用于验证语义，在模拟环境里测得的速度不能代表真机。

### 数组回归测试

先完成上述 release 构建，使用相同的 Zig 和 Linux 测试环境。第一组以独立汇编作为目标字节基准，第二组分别编译 C 源码并按行为比较，允许目标寄存器和机器码布局不同。

```sh
python3 -B validation/arrays.py --translator build/cargo/release/openbridge-isa
python3 -B validation/compiled_arrays.py --translator build/cargo/release/openbridge-isa
for kind in arrays compiled; do
    python3 validation/run_linux.py "validation/build/check-$kind-arm64" --kernel "$ARM64_KERNEL"
    python3 validation/run_linux.py "validation/build/check-$kind-x64" --kernel "$X64_KERNEL"
done
```

| 每个目标架构 | 检查内容 | 预期结果 |
| --- | --- | --- |
| 81 个汇编循环 | 返回值、整页内存、两端不可访问的保护页、同时使用五个临时寄存器、跳转距离边界 | `comparisons=82944 fingerprint=62c1c2cbad4860d4` |
| 6 个 C 函数，各两种优化级别 | 求和、异或、乘积、前缀和、原地加常数、三倍后加常数，检查数组前后及未用区 | `comparisons=13056 fingerprint=8db6a17369d0fd4c` |

C 用例使用 Zig 0.14.1 的 `-O2` 和 `-Os`，显式关闭自动向量化和循环展开。两个优化级别在 ARM64 上可能产生相同字节。测试程序仅链接仓库内自建的函数，不接受外部可执行文件作为翻译输入。
