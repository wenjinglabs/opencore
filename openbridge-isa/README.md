# OpenBridge ISA（实验模块）

[English quick start](guests/README.md)

独立 CLI 的 `run` 命令可以在 x64 和 ARM64 主机上运行部分静态 Linux 命令行程序。当前已验证 [28 个 sbase 0.1 工具](#运行-sbase-工具)的代表性用例，包括正则过滤、文本替换和排序；另可用静态 ELF 运行 [SQLite 3.50.4 的内存数据库示例（含 REAL 运算）](#运行-sqlite-内存数据库)。默认从 ELF 入口开始按基本块解释执行。可选的 [JIT 和 AOT](#jit-和-aot) 会把符合条件的计数循环翻译为宿主机器码，其余代码仍由解释器执行。原有函数翻译接口独立提供标量叶函数和单层数组循环的跨架构转换。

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
| `lower` | 标准输入 | 仅将 ASCII 大写字母转成小写 |
| `tr` | 两个单字节参数和标准输入 | 把第一个字节替换成第二个，保留其他字节 |
| `wc` | 标准输入 | 换行符数、单词数、字节数。分隔符为 ASCII 9 至 13 和空格 |
| `sum` | 标准输入 | 把每个字节作为无符号数相加，对 2⁶⁴ 取模，输出十进制数和换行符。算法与系统的 `sum` 命令不同 |

除 `echo` 外均按 4096 字节分批读取。读取本地文件可用 `"$BIN" run build/guests/x64/wc < README.md`。直接传文件名给这些示例会返回 2。示例遇到读写错误时返回 1。可按[自编译示例](guests/README.md#build-your-own-program)替换成自己的 C 程序。

### 运行 sbase 工具

用以下命令编译 [sbase 0.1](https://core.suckless.org/sbase/) 的原始 C 源码和静态 musl 运行库，并把两个架构的工具串成管道。请先完成上面的示例构建。脚本另需 Python 3.9+、Make、tar 和 Zig 0.14.1。默认用 curl 下载[官方压缩包](https://dl.suckless.org/sbase/sbase-0.1.tar.gz)，校验发布方公布的 [SHA-256](https://dl.suckless.org/sbase/sha256sums.txt) 后解压。可传入本地压缩包路径离线构建。第三方源码及二进制文件仅放在忽略的 `build/` 目录，Cargo 构建不会下载它们。

```sh
bash guests/sbase.sh
bash guests/aot.sh
BIN=build/aot/openbridge-isa
printf 'pear\napple\napple\nbanana\n' |
    "$BIN" run --auto build/sbase/x64/grep -E '^(ap|ba)' |
    "$BIN" run --auto build/sbase/arm64/sort |
    "$BIN" run --auto build/sbase/x64/uniq -c
#       2 apple
#       1 banana
printf 'apple\n' | "$BIN" run --auto build/sbase/arm64/sed 's/apple/pear/g'
# pear
python3 -B validation/run_sbase.py
# PASS: 320 checks of 28 sbase utilities on both guest architectures
```

| 类别 | 已验证程序 |
| --- | --- |
| 文本查找与编辑 | `grep`、`sed`、`cut`、`tr`、`rev`、`expand`、`unexpand`、`fold` |
| 排序和行处理 | `sort`、`uniq`、`head`、`tail`、`nl`、`paste`、`wc` |
| 字节流与校验 | `cat`、`tee`、`strings`、`od`、`cksum` |
| 参数和表达式 | `basename`、`dirname`、`echo`、`printf`、`expr`、`test`、`true`、`false` |

`build/sbase` 为原版工具，`build/guests` 为独立编写的精简示例，即使同名，选项和性能也会有区别。[验证脚本](validation/run_sbase.py)覆盖特定参数和输入，包含 UTF-8、跨缓冲区、1500 行排序、正则匹配与无匹配退出码。建议用标准输入和 shell 重定向。尚未验证所有选项，`seq` 尚未验证。上游 `fold` 遇到制表符和窄行宽时可能反复输出，测试中对含制表符的文本采用了 12 列。只运行可信程序。

### 运行 SQLite 内存数据库

这个示例不是模拟 SQL：一个[小型 C 入口](validation/sqlite/query.c)链接 SQLite 3.50.4 原版引擎，打开 `:memory:` 数据库并执行命令行给出的 SQL。数据库只在这次调用中存在。进入 `openbridge-isa`，先按上文构建 release 运行器，再使用 Zig 0.14.1 和 Python 3.9+ 编译两个架构的静态 musl ELF：

```sh
mkdir -p build
curl -fL https://sqlite.org/2025/sqlite-amalgamation-3500400.zip -o build/sqlite-amalgamation-3500400.zip
python3 -B validation/sqlite/build.py build/sqlite-amalgamation-3500400.zip
SQL='CREATE TABLE t(v INTEGER); BEGIN; INSERT INTO t VALUES(12),(30); COMMIT;
BEGIN; INSERT INTO t VALUES(99); ROLLBACK; SELECT count(*),sum(v) FROM t;'
for arch in aarch64 x86_64; do
    build/cargo/release/openbridge-isa run "build/sqlite/${arch}-query" "$SQL"
done
# 两个 ELF 均输出 2|42
python3 -B validation/sqlite/run.py
# Linux x86-64 或 AArch64 也可追加 --native，直接执行同架构 ELF 做对照
```

[构建脚本](validation/sqlite/build.py)校验上游压缩包与 `sqlite3.c`，不改动上游源码。默认纯整数配置关闭浮点和动态扩展（`SQLITE_OMIT_FLOATING_POINT`、`SQLITE_OMIT_LOAD_EXTENSION`），使用 `SQLITE_THREADSAFE=0`、`SQLITE_TEMP_STORE=3`。现在也可以在保持单线程、内存临时存储及禁用动态扩展的前提下，构建开启浮点的原版引擎：

```sh
python3 -B validation/sqlite/build.py build/sqlite-amalgamation-3500400.zip --with-floating-point
SQL='CREATE TABLE f(v REAL); INSERT INTO f VALUES(1.25),(2.5),(-0.75);
SELECT count(*),sum(v),avg(v),min(v),max(v) FROM f;'
for arch in aarch64 x86_64; do
    build/cargo/release/openbridge-isa run "build/sqlite-fp/${arch}-query" "$SQL"
done
# 两个 ELF 均输出 3|3.0|1.0|-0.75|2.5
python3 -B validation/sqlite/run.py --with-floating-point
# Linux x86-64 或 AArch64 也可追加 --native
```

在 Linux x86-64 宿主上，用解释器、`--jit`、`--auto` 对两种客户架构逐一核对输出和退出码。纯整数配置保留 18 项检查和 3 项宿主原生对照；浮点配置通过 42 项检查及 7 项宿主原生对照，覆盖原整数查询、事务提交与回滚、REAL 字面量和聚合、排序、乘除法、有符号整数转换、无穷大和 NULL 的 SQL 行为。新指令仍由解释器执行，未对浮点热点进行 JIT/AOT 翻译或性能验证。

浮点子集以默认舍入（最近值、偶数优先）、异常屏蔽和正常非正规数行为为前提，支持 ARM64 部分 S/D 标量指令、x64 部分 SSE2 双精度及必要的 128 位向量操作。尚未建模 FPCR/FPSR、MXCSR 或浮点异常状态，不保证 NaN 载荷的位级传播，不支持完整 NEON、SSE、x87 或其他舍入模式。未验证完整 `sqlite3` 交互式 CLI、磁盘持久化、并发及任意 SQL；没有为测试增加宿主文件访问或网络权限。

### JIT 和 AOT

先完成上面的构建。普通 release 版即可使用 `--jit`。运行以下命令可在本机额外生成一个预编译版，内含两个架构的示例 `wc`、`sum`、`upper`、`lower`、`tr` 共十个循环。如果已构建两版 sbase `cksum`，还会自动预编译其两个查表循环。脚本保留原有的 `build/cargo` 构建。

```sh
bash guests/aot.sh
BIN=build/aot/openbridge-isa
python3 -c 'import sys;sys.stdout.buffer.write(b"one two\n"*131072)' > build/input.txt

"$BIN" run --auto --stats build/guests/x64/wc < build/input.txt
# 131072 262144 1048576
"$BIN" run --jit --stats build/guests/arm64/sum < build/input.txt
# 93061120
printf 'one two\n' | "$BIN" run --aot build/guests/x64/wc
# 1 2 8
```

| 运行参数 | 何时使用原生代码 |
| --- | --- |
| 省略 | 全程使用解释器，适合作为结果对照 |
| `--jit` | 同一候选循环第 16 次进入时尝试即时编译，生成的代码只在本次运行内有效 |
| `--aot` | 首次进入时就查找已链接的循环，未匹配时解释执行。无需运行时生成可执行代码。未链接任何循环的运行器会报错并返回 125 |
| `--auto` | 第 16 次进入时优先查找预编译代码，未匹配时尝试 JIT，仍不可用则解释执行 |

开启任一加速模式后，`--stats` 在标准错误另列 JIT 和 AOT 成功选用的循环数、原生执行的客户指令数 `native_instructions` 和未成功选用原生代码的次数 `declined`。短输入可能来不及形成热点。判断是否真正执行过原生代码，请看 `native_instructions` 是否大于零。

[x64](src/runner/x64/lift.rs) 和 [ARM64](src/runner/arm64/lift.rs) 前端把单基本块循环转为[共用中间表示](src/runner/jit/ir.rs)。两个宿主后端均支持整数运算、无符号比较、条件选择和部分 32 位移位。循环需要固定边界、每次加一或减一的 64 位计数器和不等回跳。文件名不参与匹配。每轮最多从连续输入读取一个字节，另支持两种互斥的内存操作。

- **原位写回**。只允许写回本轮已读的那个字节。源和目标地址必须一致，在写回前不能改动地址寄存器。示例 `upper` 改成每轮都写回转换结果，不需要转换的字符保持原值。
- **只读查表**。将索引的取值范围证明为 0 至 255，要求固定表基址，整张 256×8 字节表可读且与输入位于不同区域。生成代码只接收经过检查的宿主切片，查表前再次截取低 8 位。sbase `cksum` 使用这一能力。程序外层、启动代码、其他不满足条件的循环仍由解释器处理。

**限制与回退。** 每个循环最多 24 条客户指令、96 个中间操作，生成代码最多 4096 字节。每次运行最多追踪 64 个候选地址，尝试选用 8 个原生循环。代码与热度按入口地址保留，解码缓存冲突不会重复编译同一个循环。JIT 写入可读写页后切换到只读可执行权限，实际分配以宿主页大小为准。分配或权限切换失败时保留解释执行。每批最多执行 65536 轮，先核对指令预算和整段输入的读取范围，保留最后一轮给解释器重建标志位。无法证明安全时由解释器逐条处理，保留出错指令位置。

**预编译自己的程序。** 在本模块目录下对包含合适循环的自编译程序执行 `bash guests/aot.sh build/guests/x64/custom`，也可列出多个 ELF。传入的列表会取代默认输入。如果完全没有可编译的循环，构建失败，先前成功生成的运行器仍会保留。底层命令 `openbridge-isa aot x64|arm64 FILE [FILE...]` 的架构参数表示宿主，输出供同版本 Rust 运行器链接的代码。最多接受 32 个输入，每个文件最多分析 4096 个候选回跳，最多链接 32 个不同的循环。运行时按已验证的操作序列精确匹配。可跨进程复用的产物是预编译运行器，目前没有通用磁盘 JIT 缓存或整程序 AOT。仅使用可信的 ELF 和构建输入。

### 运行边界

```text
openbridge-isa run [--jit|--aot|--auto] [--stats] [--max-steps N] [--] FILE [ARG...]
```

- `FILE` 后的参数原样传给程序。运行器在 16 字节对齐的栈上提供 `argc`、`argv`、空环境和最小辅助向量。最多 4096 个参数，包含程序路径。
- 仅支持小端 ELF64、静态非 PIE 的 `ET_EXEC`。解释器实现部分整数、访存、分支、调用、返回和向量操作，包括 x64 的条件移动、字符串操作与部分 SSE2 指令，以及 ARM64 的部分标量浮点、NEON、符号扩展和单线程独占访存。x64 的 `REP MOVS/STOS` 按元素扣减指令预算。
- [Linux 接口](src/runner/linux.rs)支持标准流的 `read`、`write`、`readv`、`writev` 和 `close`、进程退出、部分单线程运行库初始化。单次最多传输 64 KiB，向量数上限为 1024。标准流按管道处理。`brk` 保持固定，musl 可改用私有匿名 `mmap`。`mprotect` 和 `munmap` 仅支持单个匿名数据区域内的范围，不允许新增可执行映射。区域总数上限为 2048。
- 运行库可使用客户线程指针，ELF 的 `PT_TLS` 段仍不支持。暂不支持动态链接、完整浮点和 SIMD、线程、直接打开文件、网络、图形界面、APK 和 Windows EXE。随系统安装的 GNU 工具通常无法直接运行。运行器不提供安全沙箱。
- ELF 文件最多 16 MiB，最多 64 个程序头。映射总量上限 64 MiB，包含 1 MiB 栈。按段检查读写执行权限，拒绝可写可执行段和可执行栈。普通文件仅按需读取头表和可加载段，直接写入对应内存区域。管道等无法随机访问的输入仍使用有上限的缓冲区。每次运行使用独立的 256 槽基本块缓存，每槽按需存放最多 24 条已解码指令。
- 默认上限为 2.5 亿条客户指令。`--max-steps N` 可指定正整数，不限制等待标准输入的时间。程序正常退出时传递其退出码的低 8 位。运行器遇到格式、指令、访存、系统调用或步数错误会在标准错误报告原因并返回 125。
- `--stats` 将指令数、基本块缓存命中数、解码块次数、系统调用数和映射字节数写入标准错误。`mapped_bytes` 只统计客户内存区域，进程实际内存还受操作系统、缓存和分配器影响。

### 回归验证

在本目录完成上述构建后执行。脚本需要 Python 3.9+。脚本校验两种架构的真实程序输出、标准错误、退出码、跨读取边界的单词、二进制输入、缓存命中、重命名、损坏的 ELF 和指令预算。

```sh
cargo test --locked --offline
python3 -B validation/run_guests.py
# PASS: 148 guest CLI checks (x64 and arm64)
python3 -B validation/run_native.py --runner build/cargo/release/openbridge-isa --jit-only
# PASS: 428 engine comparisons, 100 verified long native runs
# 完成 bash guests/aot.sh 后
python3 -B validation/run_native.py
# PASS: 642 engine comparisons, 150 verified long native runs
```

本版在 Apple Silicon macOS 上分别测试了普通版和预编译版。脚本逐项对照解释器的输出、退出码、指令计数、缓存统计和步数截断位置。另在 Linux ARM64 虚拟机中运行 x64 示例，在 Linux x64 虚拟机中运行 ARM64 示例，每台通过 336 项示例检查。另在每台虚拟机上用宿主架构的 28 个 sbase 工具作为对照，分别比较另一架构在解释器、JIT、AOT 和自动模式下的退出码及标准输出和错误，每台 112 次对照均一致。虚拟机分别使用 QEMU HVF 和 TCG，测试覆盖程序行为，不能据此推断真机性能。

### 性能与内存

在本目录完成 release 和示例构建后，可以用 Python 3.9+ 在 macOS 或 Linux 比较两个版本。`--baseline` 可省略。测试会为每个版本预热一次，交替运行，检查标准输出、退出码、客户架构和指令数，报告从启动到退出的耗时中位数及最大常驻内存（RSS）。

```sh
python3 -B validation/bench_guests.py
# 比较同一运行器的解释器、JIT、AOT，需要先执行 bash guests/aot.sh
python3 -B validation/bench_guests.py --native --runner build/aot/openbridge-isa --runs 15
# 可选，生成两个各含 12 MiB 只读数据的 ELF，保留已有的 custom 程序
bash guests/build.sh --large-image
python3 -B validation/bench_guests.py --large-image --runs 15 --baseline /path/to/previous/openbridge-isa
```

#### v4 实测

先执行 `bash guests/build.sh`、`bash guests/sbase.sh` 和 `bash guests/aot.sh`，然后运行以下命令。测试需允许创建 JIT 代码页。

```sh
python3 -B validation/bench_guests.py --native --runner build/aot/openbridge-isa --sbase build/sbase --runs 15
```

在 Apple Silicon Mac 上使用 Rust 1.101.0 的 release 构建，移除符号。每次从常规文件读取 1 MiB 的 `one two\n` 重复文本。每项预热一次并轮换顺序测量 15 轮。下表是同一运行器从启动到退出的耗时中位数，单位为毫秒。脚本核对输出、指令数和原生执行标志。

| 客户程序 | 解释器 | JIT | AOT | 三种模式中最高 RSS |
| --- | ---: | ---: | ---: | ---: |
| x64 / sbase cksum | 30.148 | 3.608 | 3.542 | 2144 KiB |
| ARM64 / sbase cksum | 22.039 | 3.896 | 3.981 | 2160 KiB |
| x64 / 示例 upper | 23.698 | 3.584 | 3.462 | 2080 KiB |
| ARM64 / 示例 upper | 19.350 | 2.449 | 2.329 | 2064 KiB |
| x64 / 示例 tr | 16.419 | 2.426 | 2.460 | 2064 KiB |
| ARM64 / 示例 tr | 18.950 | 2.487 | 2.403 | 2064 KiB |
| x64 / 示例 cat | 2.313 | 2.249 | 2.314 | 2064 KiB |
| ARM64 / 示例 cat | 1.831 | 1.872 | 1.879 | 2064 KiB |

`cksum` 在 `--auto` 下均输出 `2938091772 1048576`。按 `native_instructions / instructions` 计算，原生执行占比约为 x64 的 99.4% 和 ARM64 的 99.3%。这一比例按客户指令数计算，不能直接当成耗时比例。`cat` 主要做输入输出，未观察到稳定提速。其余 sbase 工具仅验证了功能，实际收益需要按程序和输入测量。

#### 历史结果（v3 循环原生执行）

在 Apple Silicon Mac 上使用 Rust 1.101.0 的 release 构建，移除符号。输入为 1 MiB 的 `one two\n` 重复文本，每项预热一次并轮换顺序测量 15 轮。下表单位为毫秒，包含进程启动和输入输出。对照组为 [v2 解释器](https://github.com/wenjinglabs/opencore/commit/2c378ac111d600400150e172ff0c938165f829ed)。各列使用相同的 Zig 0.14.1 示例文件，后三列使用同一份含四个预编译循环的运行器。

| 客户程序 | v2 | 本版解释器 | `--jit` | `--aot` |
| --- | ---: | ---: | ---: | ---: |
| x64 / wc | 27.044 | 27.992 | 4.169 | 4.139 |
| ARM64 / wc | 21.926 | 22.502 | 2.302 | 2.190 |
| x64 / sum | 9.212 | 9.853 | 1.472 | 1.447 |
| ARM64 / sum | 9.490 | 9.858 | 1.506 | 1.450 |
| x64 / upper | 16.656 | 17.534 | 17.621 | 17.571 |
| ARM64 / upper | 17.892 | 18.387 | 18.526 | 18.344 |
| x64 / cat | 1.738 | 1.745 | 1.750 | 1.750 |
| ARM64 / cat | 1.739 | 1.787 | 1.754 | 1.799 |

相对 v3 解释器，两个 `wc` 的 AOT 加速比分别约为 6.76× 和 10.27×。JIT 已能获得大部分收益。AOT 的主要用途是让已知循环在禁用运行时编译时也能走原生路径。当时的 `upper` 和 `cat` 没有命中可编译循环。默认解释路径较 v2 有小幅回退，x64 的 `upper` 耗时增加约 5.3%。本版各组峰值 RSS 为 2032 至 2048 KiB，v2 为 1984 至 2032 KiB。这些数据只反映本机上的示例程序。

#### 历史结果（v1 至 v2）

下面的结果来自同一台 Apple Silicon Mac。使用 Rust 1.101.0 构建两版 release 运行器，保留各自的 Cargo 编译配置，均移除符号。旧版为 [2abaaf2](https://github.com/wenjinglabs/opencore/commit/2abaaf2439960a31e34e463f969e4c8c9717a9d4)。新旧运行器使用相同的 Zig 0.14.1 示例二进制文件。标准输入为重复 131072 次的 `one two\n`，共 1 MiB。每项各测 15 次。

| 客户程序 | v1 中位耗时 | v2 中位耗时 | 加速比 |
| --- | ---: | ---: | ---: |
| x64 / wc | 101.63 ms | 27.01 ms | 3.76× |
| x64 / upper | 46.79 ms | 16.62 ms | 2.82× |
| x64 / cat | 1.76 ms | 1.75 ms | 1.00× |
| ARM64 / wc | 49.67 ms | 23.53 ms | 2.11× |
| ARM64 / upper | 41.42 ms | 19.29 ms | 2.15× |
| ARM64 / cat | 1.78 ms | 1.74 ms | 1.02× |

上述流式程序的峰值 RSS 仍在 2 MiB 左右。另用 [large_image.c](validation/large_image.c) 单独测加载内存。它输出只读数据段的首尾字节 `AZ`，不消费标准输入。x64 的峰值 RSS 从 26704 KiB 降到 14272 KiB，ARM64 从 26704 KiB 降到 14320 KiB。临时副本的减少对大文件更显著。

v2 在解码时确定下一条指令的地址，按基本块核算步数，缓存最近访问的数据段且每次仍检查权限和边界。x64 会跳过后续指令覆盖且无人读取的标志位计算，ARM64 会预先处理条件判断和无效移位。release 构建使用单个代码生成单元和完整链接时优化，代价是编译更慢。另将旧版也改用相同编译配置做了 9 轮对照，x64 和 ARM64 的 `wc` 加速比分别为 3.31× 和 1.81×。读写占主导的 `cat` 未见稳定提速。这些结果只适用于所测宿主和程序。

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
