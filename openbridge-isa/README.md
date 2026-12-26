# OpenBridge ISA（实验模块）

[English quick start](guests/README.md)

本模块可以在 x64 和 ARM64 主机上运行一小部分静态 Linux 命令行程序。独立 CLI 的 `run` 命令读取 ELF 入口，按基本块解码并解释执行。原有翻译接口仍然只转换标量叶函数和单层数组循环，返回另一种架构的机器码。两条路径各自独立，整程序运行尚未接入原生 JIT。

## 运行第一个程序

从仓库根目录开始。构建运行器需要 Rust 1.88+ 和 Cargo。构建示例需要 Bash 和 Zig 0.14.1，可设置 `ZIG` 为 Zig 可执行文件的绝对路径。运行已编译的 ELF 无需 Zig、QEMU 或 Linux 虚拟机。

```sh
cd openbridge-isa
cargo build --release --locked --offline
bash guests/build.sh
BIN=build/cargo/release/openbridge-isa

printf 'hello world\n你好\n' | "$BIN" run build/guests/x64/wc
# 2 3 19

"$BIN" run build/guests/arm64/echo "OpenBridge" "你好" |
    "$BIN" run build/guests/x64/upper
# OPENBRIDGE 你好

printf 'hello\n' | "$BIN" run --stats build/guests/arm64/cat
# hello
```

`x64` 和 `arm64` 目录分别存放 x86-64 和 AArch64 可执行文件。运行器读取 ELF 的架构字段，文件名可以更改。这里的程序由 [guests](guests/) 中的 C 和汇编源码独立编译，功能如下。

| 程序 | 输入 | 输出 |
| --- | --- | --- |
| `echo` | 命令行参数 | 以空格连接并附加换行，按字面量保留 `-n` 等选项 |
| `cat` | 标准输入 | 原样复制所有字节，包括零字节 |
| `upper` | 标准输入 | 仅将 ASCII 小写字母转成大写 |
| `wc` | 标准输入 | 换行符数、单词数、字节数。分隔符为 ASCII 9 至 13 和空格 |

后三个程序按 4096 字节分批读取。读取本地文件可用 `"$BIN" run build/guests/x64/wc < README.md`。直接传文件名给这些示例会返回 2。示例遇到读写错误时返回 1。可按[自编译示例](guests/README.md#build-your-own-program)替换成自己的 C 程序。

### 运行边界

```text
openbridge-isa run [--stats] [--max-steps N] [--] FILE [ARG...]
```

- `FILE` 后的参数原样传给程序。运行器在 16 字节对齐的栈上提供 `argc`、`argv`、空环境和最小辅助向量。最多 4096 个参数，包含程序路径。
- 只支持小端 ELF64、静态非 PIE 的 `ET_EXEC` 和部分整数、访存、分支、调用及返回指令。仅支持 `read(0)`、`write(1/2)`、`exit`、`exit_group`。每次最多传输 64 KiB。标准库启动代码也可能用到尚未实现的指令或系统调用。
- 暂不支持动态链接、TLS、浮点或 SIMD 程序、线程、打开文件、网络、图形界面、APK 和 Windows EXE。随系统安装的 GNU 工具通常无法直接运行。只使用可信程序，运行器不提供安全沙箱。
- ELF 文件最多 16 MiB，最多 64 个程序头。映射总量上限 64 MiB，包含 1 MiB 栈。按段检查读写执行权限，拒绝可写可执行段和可执行栈。普通文件仅按需读取头表和可加载段，直接写入对应内存区域。管道等无法随机访问的输入仍使用有上限的缓冲区。每次运行使用独立的 256 槽基本块缓存，每槽按需存放最多 24 条已解码指令。
- 默认上限为 2.5 亿条客户指令。`--max-steps N` 可指定正整数，不限制等待标准输入的时间。程序正常退出时传递其退出码的低 8 位。运行器遇到格式、指令、访存、系统调用或步数错误会在标准错误报告原因并返回 125。
- `--stats` 将指令数、基本块缓存命中数、解码块次数、系统调用数和映射字节数写入标准错误。`mapped_bytes` 只统计客户内存区域，进程实际内存还受操作系统、缓存和分配器影响。

### 回归验证

在本目录完成上述构建后执行。第二项需要 Python 3.9+。脚本校验两种架构的真实程序输出、标准错误、退出码、跨读取边界的单词、二进制输入、缓存命中、重命名、损坏的 ELF 和指令预算。

```sh
cargo test --locked --offline
python3 -B validation/run_guests.py
# PASS: 78 guest CLI checks (x64 and arm64)
```

本版在 Apple Silicon macOS 上执行了两种架构的示例，另在 Linux ARM64 虚拟机中运行了 x64 示例，在 Linux x64 虚拟机中运行了 ARM64 示例。虚拟机分别使用 QEMU HVF 和 TCG，测试覆盖程序行为，不能据此推断真机性能。

### 性能与内存

在本目录完成 release 和示例构建后，可以用 Python 3.9+ 在 macOS 或 Linux 比较两个版本。`--baseline` 可省略。测试会为每个版本预热一次，交替运行，检查标准输出、退出码、客户架构和指令数，报告从启动到退出的耗时中位数及最大常驻内存（RSS）。

```sh
python3 -B validation/bench_guests.py
# 可选，生成两个各含 12 MiB 只读数据的 ELF，保留已有的 custom 程序
bash guests/build.sh --large-image
python3 -B validation/bench_guests.py --large-image --runs 15 --baseline /path/to/previous/openbridge-isa
```

下面的结果来自同一台 Apple Silicon Mac。使用 Rust 1.101.0 构建两版 release 运行器，保留各自的 Cargo 编译配置，均移除符号。旧版为 [2abaaf2](https://github.com/wenjinglabs/opencore/commit/2abaaf2439960a31e34e463f969e4c8c9717a9d4)。新旧运行器使用相同的 Zig 0.14.1 示例二进制文件。标准输入为重复 131072 次的 `one two\n`，共 1 MiB。每项各测 15 次。

| 客户程序 | 旧版中位耗时 | 本版中位耗时 | 加速比 |
| --- | ---: | ---: | ---: |
| x64 / wc | 101.63 ms | 27.01 ms | 3.76× |
| x64 / upper | 46.79 ms | 16.62 ms | 2.82× |
| x64 / cat | 1.76 ms | 1.75 ms | 1.00× |
| ARM64 / wc | 49.67 ms | 23.53 ms | 2.11× |
| ARM64 / upper | 41.42 ms | 19.29 ms | 2.15× |
| ARM64 / cat | 1.78 ms | 1.74 ms | 1.02× |

上述流式程序的峰值 RSS 仍在 2 MiB 左右。另用 [large_image.c](validation/large_image.c) 单独测加载内存。它输出只读数据段的首尾字节 `AZ`，不消费标准输入。x64 的峰值 RSS 从 26704 KiB 降到 14272 KiB，ARM64 从 26704 KiB 降到 14320 KiB。临时副本的减少对大文件更显著。

本版在解码时确定下一条指令的地址，按基本块核算步数，缓存最近访问的数据段且每次仍检查权限和边界。x64 会跳过后续指令覆盖且无人读取的标志位计算，ARM64 会预先处理条件判断和无效移位。release 构建使用单个代码生成单元和完整链接时优化，代价是编译更慢。另将旧版也改用相同编译配置做了 9 轮对照，x64 和 ARM64 的 `wc` 加速比分别为 3.31× 和 1.81×。读写占主导的 `cat` 未见稳定提速。这些结果只适用于所测宿主和程序。

## 与主项目的边界

- 模块有自己的 Cargo 工作区、锁文件和测试，没有第三方 Rust 依赖。默认 Gradle 构建、原 Rust 工作区和发布清单均未引用它。
- 仅可选的 `bridge/` 适配层依赖现有 `openbridge-api`。`IsaModule` 和 `ArrayModule` 分别注册 `isa.translate` 和 `isa.translate.array`，可单独挂载和注销。Rust 核心和 CLI 可以单独使用。
- 原有游戏进程、启动参数和桥接 API 不变。现阶段没有新增游戏 JVM 请求入口，也没有发布 Android DEX 或动态库。以后接入宿主时，可单独评审加载、分发与回退策略。
- 按时间倒序撤销运行器优化和加入 ELF 运行器的提交即可回到仅翻译函数的版本。如需移除整个模块，按时间倒序撤销本模块的全部提交。从本目录运行时，Cargo 产物放在父项目已忽略的 `build/cargo/`。如果从仓库根目录通过 `--manifest-path` 指定本模块，请同时设置 `CARGO_TARGET_DIR` 或在撤销前清理模块的 `target/`。

## 函数翻译快速验证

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
