# OpenCore Bench 0.1.0：Android ARM64 原生机制测试

**这是独立、无游戏素材的测试 App，不是 Minecraft、启动器或完整引擎。**
作用是在用户的 ARM64 手机上运行确切固定源码的 Rust A/B 微基准，从真正设备
获得线程 CPU 时间和同输入结果一致性。只包含 FreeList 和 bounded top-k 两组
历史 MIT 带出处的源码片段，没有游戏世界、游戏资源、模组、帐号、网络连接或后台监控。

## 如何测试

安装交付的签名 APK（Android 8.0/API 26 起，ARM64-v8a）。打开 OpenCore Bench，
保持前台，先点「快速测试」，稳定温度后点「完整测试」。保存/分享 JSON，
保留初始热状态、每个样本的 A/B 顺序、单位和原始值。结果只在进程中保存；
退出进程前使用系统文件选择器导出。未授权的权限无需授予。
A/B 同在一个进程，避免装两次不同 APK，保持同版本和固定工作负载。
这些微基准不涉及渲染帧、真实地形/存档、Android 进程 PSS、功耗、整机温度或玩家体验。
报告里的系统 thermal status 是 OS 状态码而不是温度/能量，不可推导真实 FPS。
初次安装、显示/旋转、系统文件选择器分享和 Android 驱动运行仍需手机验证。

## 实验和证据

四个场景：FreeList 碎片未命中/首项命中；Top-K 打乱顺序/降序。
快测 6 对/每场景，全测 12 对/每场景。独立位图/full-sort oracle 前后验证；
warm-up 不记录，AB/BA 交替，若结果不匹配不输出性能样本。
A、B 使用相同 Rust 编译参数；报告的是 CLOCK_THREAD_CPUTIME_ID 纳秒，
不是墙钟/游戏帧/PSS。Top-K 分别报告其 Vec 的容量字节，不是全部内存。
反例输入同样保留，不筛掉慢数据。参见 [原生机制说明](native/README.md)
和 [确切源码出处](native/PROVENANCE.md)。

云端 Linux x86_64 主机 4 项 Rust 单测，通过快/全各两次的 144 对样本、
独立 Python oracle、实际 Rust->C JNI->Java 宿主调用及异常测试。
APK 的独立静态检查在 [QA](qa/README.md) 和 [审查](review/REVIEW.md)。
**未安装/执行在真实 Android 设备，严禁依据这些结果报告 FPS 或胜过 FCL。**

## 构建（不需要完整历史引擎、Gradle 或游戏输入）

固定工具链：Rust 1.97.0 host/Android 标准库、Android SDK 35 与 Build Tools 35.0.0、
NDK r27c、JDK21。在 Linux x86_64 无需系统级安装。该方案不同于完整历史 Starling
引擎精确 CI 构建（详见 ../docs/android-ab-plan.md）；这里只编译两个原生 helper 片段。
工具链锁与 SHA256 来自已核验官方发行清单：
[toolchain-lock.json](tools/toolchain-lock.json)。在空目录下载约 900 MB，解压需数 GB；
确保有 JDK21 的 java/jdk.compiler、curl、tar、unzip。脚本不会访问游戏文件。

```sh
python3 tools/provision-linux.py --output /tmp/opencore-bench-tools
export TOOLS=/tmp/opencore-bench-tools
export RUSTC="$TOOLS/rust/bin/rustc"
native/build-native.sh host /tmp/opencore-bench-host
/tmp/opencore-bench-host/phone-bench-host 0
native/build-native.sh android /tmp/opencore-bench-android
export RUST_STATICLIB=/tmp/opencore-bench-android/libphonebench.a
export LICENSE_FILE="$PWD/native/LICENSE-Starling-MIT"
export NOTICE_FILE="$PWD/native/THIRD_PARTY_NOTICES.md"
# 在私有位置设置自己的临时测试签名密钥，密码经环境变量，不打印/提交。
export KEYSTORE=/path/to/private-test-store.p12
read -r -s -p 'Private test signing password: ' BENCH_KS_PASS
export BENCH_KS_PASS
./package.sh
unset BENCH_KS_PASS
```

包名 com.wenjinglabs.opencorebench；minSdk 26/targetSdk 35。
APK 无声明权限，签名 v2/v3，ELF LOAD 与 ZIP .so 16KiB 对齐。
JNI version script 只公开必要入口，同一静态原生库连接后 strip 的 .so
从 1,199,096 B 降至 367,224 B；不声称实际内存/加载时间减少。
本次交付 APK 426,834 B，SHA256
`33d4122464a3aea92d253205a325b0e1d033916e7a067d5d64baed710f31b47a`。
独立验签、包内容和签名证书摘要见 [验收](review/artifact-audit.txt)。
签名为临时测试密钥，不是商店发布密钥。新签名不能覆盖旧签名应用；
如未来测试包不再使用同一密钥，请先导出成绩，再由用户决定是否卸载。
不提交 APK 二进制、临时密钥、凭据、工具链归档、编译产物。
