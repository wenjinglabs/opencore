# Pointer grab：消除触摸查询的光标锁竞争

## 问题和改动

本次只修改 [native/egl_glfw_bridge.c](../../native/egl_glfw_bridge.c) 的一个共享标志位。基线是公开源码提交 a8c7927e55dc009cd385456c601c2d911b571b9d。修改不涉及渲染器、EGL 帧提交、Java API、队列批量策略、鼠标坐标或游戏资源。

[Native.nativeIsPointerGrabbed()](../../opencore/src/main/java/io/opencore/core/Native.kt) 由 [MinecraftSurface.onTouchEvent](../../opencore-compose/src/main/java/io/opencore/compose/MinecraftSurface.kt) 在手指按下及已有主指针的后续事件中查询。[AdaptiveGameControlsOverlay](../../opencore-controls/src/main/java/io/opencore/controls/GameControlsOverlay.kt) 也可选择使用该标志，按帧同步并带 100 ms 延时轮询。这里描述的是源码中的调用路径，不是手机实测的调用频率。

旧实现的 JNI 查询每次竞争 g_input_cb_lock，与更新位置、切换抓取模式等写入共享同一把互斥锁。另一个问题是模式设置函数释放互斥锁后，调试日志仍读取普通 int；若同时有新的模式设置调用，C11 下该读写可能形成数据竞争。

新实现使用 atomic_int g_grabbing：

| 操作 | 原实现 | 新实现 |
| --- | --- | --- |
| GLFW/SDL 模式设置 | 原互斥锁内普通写入 | 原互斥锁内 release store，仍归一化为 0 或 1 |
| Java/JNI 查询 | 获取原互斥锁、读值、释放锁 | 一次 acquire load，不获取该互斥锁 |
| 相对光标移动 | 原互斥锁内读标志并更新坐标 | 原互斥锁内 relaxed load，保留原坐标/输出参数/返回值逻辑 |
| 原调试日志 | 解锁后普通读取 | 解锁后 relaxed load，保留日志格式 |

JNI 查询只观察模式标志，不提供模式、坐标、回调及输入队列的原子联合快照。查询与模式发布重叠时，可以在发布前返回旧值，在发布后返回新值，即使设置线程仍持有互斥锁。日志同样可能记录另一设置线程的新值，不保证是本次传参；原日志位置和语义没有改成事务。其他写入及光标移动仍需原锁，因此不能称整个输入路径无锁。

## 已验证的宿主正确性（不测速度）

在 Linux x86_64 上使用 NDK r27c Clang 18.0.1、真实源码及自编合成事件/平台替身，分别构建旧 A 与候选 C。以下是已经执行并复核的宿主测试范围：

- 旧 A 和候选 C 各执行 15 个子进程，共 30 个：直接 C/JNI 标志位测试，实际 GLFW 与 SDL 路径各一，五项既有控制器、刷新率、输入队列和时钟功能回归，以及七种现有 EGL 提交统计开关工况。均通过既定正确性检查。
- 直接测试确实调用原生产翻译单元的 JNI getter，而非重写的模拟 getter。持有原光标锁时，旧 A 查询必须等待，新 C 查询可以完成且观察到正确的 0/1；设置和移动仍等待原锁。锁内发布前/后两种受控调度以及设置与移动的先后次序符合各自定义。
- 两组各执行 32,768 轮同步发布、共 65,536 次双读者查询；20,000 次固定抓取移动、40,000 次查询；另有 32,768 次混合移动/模式切换/查询，验证成功和拒绝计数及实际坐标守恒。候选 C 另执行两个设置线程和读者并发，验证布尔日志值、总计数与最终状态。这里只报告实际执行的功能工作量，不把线程调度下的混合成功比例当成性能收益。
- 普通 GLFW 17 项回调序列和 SDL 23 项事件（每项完整 128 字节结构的测试规范化比较）在 A/C 一致。持锁、回调、输入事件次序、引用计账及其他原有回归没有预期外差异。
- 宿主实际桥接库的公开定义 ABI 仍为 62 个符号，其中 Java JNI 名称 21 个、Native 类 JNI 名称 19 个；GLFW 133 个，SDL 1,049 个。此处只说明宿主编译链接证据，不能代替 Android ARM64 检查。

上述测试使用自编合成工作量，没有运行 Android、ART、真实 JVM、游戏或真实 GPU；没有测量时间，也没有 ThreadSanitizer 全路径验证。

## 可复现的直接回归

本页附带的 [pointer_grab_host.c](../../native/tests/pointer_grab_host.c) 是上述已经执行的直接测试的原样源码，使用链接器 wrap 观察生产互斥锁，只有宿主测试二进制包含观察代码。[check_pointer_grab_host.py](../../scripts/check_pointer_grab_host.py) 是新增的便携复现包装：复制已核对的六个本地 NDK 头文件和现有宿主测试头，不把 Android sysroot 放入 Linux libc 搜索路径；使用 Linux 目标编译实际 C 文件及 GNU ld 的 section GC 和 wrap，然后执行一次断言检查。包装脚本自身已在隔离的新 C 源码树上实际运行一次，退出码为 0、标准错误为空，17 行断言记录完整且以 DIRECT_COMPLETE,1,0 结束。此次复现没有测量时间，也不代替上述完整的 A/C 证据。

在 Linux x86_64（Debian/Ubuntu 风格系统头文件路径）、已有可信 NDK r27c 27.0.12077973 及本机 GCC/libc 开发工具的环境，从项目根目录运行：

    export ANDROID_NDK_HOME=/path/to/existing/ndk/27.0.12077973
    python3 -I -B scripts/check_pointer_grab_host.py

默认检查新 C 查询不获取锁。若已有单独的旧基线工作树，可用同一个测试源码对其 native 目录做历史对照：

    python3 -I -B scripts/check_pointer_grab_host.py \
        --native-dir /path/to/old-worktree/native --expect-locked-baseline

成功时会输出各功能断言记录及 DIRECT_COMPLETE；脚本只在临时目录生成宿主二进制，不下载、不修改生产源码、不需要 Android 模拟器、JDK 或真实游戏。该公开复现只是直接标志位回归，不覆盖完整的 GLFW/SDL 和其他既有回归。

## ARM64 API29 交叉编译与指令检查

实际独立阶段的执行程序已报告通过，完整原始结果也经过独立复核。下面只列交叉编译和静态指令结果。

| 检查 | 已观察到的实际阶段结果 |
| --- | --- |
| 官方工具链 | NDK r27c 27.0.12077973、Clang 18.0.1、aarch64-unknown-linux-android29 |
| 交叉编译规模 | A/C × Surface-ready OFF/ON 四组，24 个共享库、16 个 Android PIE 测试程序，157 项编译/链接/静态检查命令 |
| ELF / ABI | 40 个 ARM64 ELF 的 16 KiB PT_LOAD 对齐、不可执行栈、API29 note、SONAME、类型和版本化导入/导出及依赖检查通过；无新增依赖或 atomic helper；桥接库 62 个公开符号、21 个 Java JNI 名称（19 个 Native 类 JNI 名称），GLFW 133、SDL 1,049 |
| A getter | OFF/ON 均为 16 条静态指令，实际 mutex lock、32 位 LDR、unlock、ret |
| C getter | OFF/ON 均为 6 条静态指令：ADRP、ADD、LDAR w8、CMP、CSET、RET；只有一次对真实标志地址的 32 位 acquire load，无调用、无栈、无其他内存访问 |
| C setter 与 move | 两模式均在原 mutex 内 STLR release，unlock 后保留 LDR 日志读取；相对移动仍在原 mutex 内 LDR，按原零值分支及两组 double 读写/输出参数更新。已另行核对不移动分支和解锁 |
| 数据尺寸与其他库 | 标志仍为 4 字节，原 mutex 40 字节、两个坐标各 8 字节，两模式 A/C .bss 总计均 60,632 字节；GLFW、SDL、TTS shim 库仍与对应基线逐字节一致。A 桥接库也与前一确切基线一致 |
| ARM 目标程序实际执行次数 | 0；所有 ARM DSO/PIE 只交叉编译、链接和检查 |
| 完整原始证据的独立审查结论 | 通过：563 项原始记录、全部 157 项工具调用、40 个 ELF、依赖和符号指令检查已独立复核。 |

以上静态指令数不是动态处理器周期，也没有假定特定 SoC 的 LSE 能力、GPU 或驱动行为。

## 性能及设备证据边界

目标是移除 Java 触摸查询中一个可阻塞的锁依赖并修复上述数据竞争。宿主受控持锁等待检查不是 Android UI p99 时间测量。即使 ARM64 指令为直接 LDAR 等，也只说明机制，不代表 JNI 过渡成本、GPU、FPS、帧尾、功耗、温度、整游戏内存或整合包兼容性改善。任何此类主张都需同机同画质、同整合包和负载的真实运行验证。
