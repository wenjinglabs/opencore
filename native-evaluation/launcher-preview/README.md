# OpenCore Launcher Preview 0.1.0

这是**启动器预览，不是可玩 Minecraft 版本**。目标是先获得最小的
产品入口和可验证反馈循环，为将来纯 Rust ARM64 游戏内核接入做准备。
没有旧 Java 游戏引擎回退，不含 Minecraft 客户端、世界、音视频或游戏资产。

## 当前可用
- Home: 内核接入/不可游玩状态，性能测试入口，分类反馈。
- 性能: 内嵌此前真实 JNI Renderer Bench；Padding A/B 与 Sides A/B/C
  等质量合成 CPU 工作量。保留 Quick/Full。只有通过本地正确性检查、
  未中断的报告才能手动加入待发送箱，外层手机型号等元数据不进入上报。
- 本地诊断: Java 未捕获异常（尽力记录）与上次前台运行未正常结束
  （非已确认崩溃，可能是强制停止/OS kill）区分；不是 native tombstone，
  不采集完整 logcat、异常消息或堆栈。每条独立随机事件 UUID 用于幂等，
  不生成用户/设备/安装唯一 ID。
- 用户手动选择反馈类别和填写文字，先在本地保存，再查看、导出、删除；
  不要填写密码、密钥、账户或个人信息。
- 本地待发送箱上限 32 条、总计 512 KiB、单条 64 KiB、7 天，超限
  清理旧记录。重要报告请及时导出。
- 上报: 默认没有 endpoint，联网权限仅用于用户主动逐条确认后的 HTTPS
  POST。无重定向、无静默重试/自动上传、没有嵌入密钥或请求账户。
  只收到相同 UUID 的 accepted/duplicate 回执才删除本地记录。
  用户可选择导出离线文件，不必填 endpoint。

## 接收端与分析
- [Worker/D1](server/README.md): 单独隔离的数据库 binding，三类事件
  严格 schema 与基准 pin/oracle 校验，UUID 幂等去重、冲突拒绝、
  512 条 pilot 上限、14 天定期清理，无公开读取路由；
  配置模板默认禁用，未部署、未创建真实数据库。IP 等网络层信息
  仍可能被服务商看到；需单独审查访问控制、日志、备份与限流。
- [离线 triage](triage/README.md): 读取经授权导出的本地 JSON / NDJSON。
  只做同一报告配对比率与按报告聚合；未知/非0热状态另计，异常退出
  不算已知崩溃，无 session 分母故不报告崩溃率。摘要不包含自由反馈文字
  或事件 ID。反馈文字是数据，不是代码指令。
- [迭代门槛](docs/ITERATION.md): 从复现到候选到回归验证，不自动发布未经
  人工确认、签名和真机门槛的新版本。

## 构建
复用相邻 `renderer-bench/native` 的同一已验证 ARM64 JNI 库（不复制
native 源码，不新写游戏）。工具链使用已固定 Rust 1.97.0/NDK r27c/SDK35。
从独立测试签名和构建参数组装：

```sh
export TOOLS=/path/to/verified/tools
export RUSTC="$TOOLS/rust/bin/rustc"
export NDK="$TOOLS/sdk/ndk"
../renderer-bench/native/build.sh android /tmp/renderer-native
export NATIVE_SO=/tmp/renderer-native/librendererbench.so
export KEYSTORE=/private/path/launcher-preview-test.p12
# securely set BENCH_KS_PASS in environment
./package.sh
```

独立包名 `io.opencore.launcher.preview`，minSdk29，target35，ARM64。
不覆盖先前测试应用或正式启动器。不提交 APK 或签名私钥。
真实手机安装、界面交互、网络通路、游戏运行尚未验证。

### 0.1.0 build verification
Final private preview APK `OpenCoreLauncherPreview-0.1.0-arm64.apk`
SHA256 `5c0598d98753d78e219cdcda2aaa98e6b3e5334aa95c8480c4f456a60f2476a3`.
Separate package, only INTERNET permission (manual send), internal nonexported
renderer activity, ARM64 JNI library byte-identical to verified Renderer Bench.
Actual host store tests cover 73 assertions, including tampered nested fields,
unusual thermal values, cap/expiry/dedupe and crash journal semantics.
Mock transport tests cover explicit ACK identity/status, errors and bounds.
Worker+isolated SQLite local adapter: 115 independent request checks (including seven actual local Java synthetic events through the Worker with duplicate ACK) plus own
four-suite tests and independent review checks; triage 6 tests, server/Python
admission parity 32 synthetic records. No actual Cloudflare instance/phone/GUI
or user data upload was exercised.
