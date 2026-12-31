# OpenCore Adaptive Bench 0.2.0：真机三臂测试、热配置/冷更新、报告上报

这是独立、无游戏素材的 Android ARM64 机制基准工具，不是 Minecraft 游戏 APK，
不宣称游戏帧率/功耗/整机内存。包名 com.wenjinglabs.opencorebench.adaptive，
与旧 OpenCore Bench 0.1.0 可同时安装，Android 8/API26+，target 35。

## 真机复测

A = 历史原版；B = 上轮有界分区；C = 本轮 exact reentry ring；
参见 [算法/集成切片](../experiments/adaptive-topk/README.md)。
9 个场景包含与 0.1 完全相同的 shuffled/descending（8192 × 24B 键、k64）
和升序、晚破序、分段、早破序、小随机、真实宽度 48B 键乱序/逆序。
快测/全测每场景各 6/12 组三臂样本，六种 ABC 执行顺序等量；
同初始数据、同编译参数、每组各变体重复、保留全部原始 thread_cpu_ns。
所有场景逐元素与独立全排序比对；若最后一项失败也拒绝原生整份计时。
CPU 指样本内该线程消耗，不是帧 P99/整机温度/实际耗电。
Vec capacity 字节只代表这些候选容器持有的槽，不代表 RSS/PSS。
报告无持久设备 ID，包含设备型号/ABI/系统及操作系统热状态。
中断前台或 Java 验证无效不显示分数、不自动上传。

## 三种更新/传输行为

- **热配置**：用户主动设置 HTTPS manifest 地址、检查并确认应用。
  仅允许 schema_version=1、递增 config_version、case_mask 1–511 位掩码、work_multiplier 1–4；
  下次执行时 JNI 传入 Rust 验证相同值，默认九场景/倍率1，快速/完整 6/12 三臂组固定。
  只改已有用例的参数，不加载远程 DEX、JAR、so 或脚本。错误高版本可经显式确认恢复内置配置。
- **冷更新**：更高 versionCode 后续 APK 必须过 HTTPS 同源、长度、SHA256、实际包名和
  安装版本、当前完整证书集合相等校验；本地私有只读 URI 交给系统安装器，由用户确认。
  不调用静默安装、不覆盖旧签名包、不绕过授权。
  本次测试签名并非稳定生产签名；云端工作区重建会丢失临时密钥。
  要让后续安装始终覆盖而不卸载，应由用户一次性指定专用长期测试签名身份并安全备份，
  不能把私钥写到源、Worker、公开仓库或聊天。不在此仓库提供或持久化密钥。
- **报告上报**：用户输入自己的 HTTPS 端点和令牌，默认不联网且自动开关关闭。
  仅前台完成的有效报告允许自动发送；可手动发送、重试、丢弃本地队列。
  UUID、私有持久化队列与 ACK 幂等；失败保留且不会向改过的新主机转送。
  令牌经 Android Keystore 保护，不放入报告/日志/源码；不上传账户、序列号或世界信息。
  服务器/网络运营商仍可能观察连接元数据，测试报告由服务所有者保管。

新增声明 INTERNET 和 REQUEST_INSTALL_PACKAGES，仅进行上述明确动作。
没有存储或账号权限；使用系统文件选择器保存 JSON。
Google Play 版如将来发布需另走 Play 更新，不包含侧载更新功能。
Android 官方：[签名](https://developer.android.com/studio/publish/app-signing)、
[应用更新](https://developer.android.com/google/play/app-updates)、
[动态代码加载风险](https://developer.android.com/privacy-and-security/risks/dynamic-code-loading)。

## Cloudflare Worker + D1

按用户选择，提供 [Workers+D1 部署模板](server/cloudflare/README.md)：

- POST /v1/reports 需报告令牌；同 UUID/内容重试只入库一次；冲突拒绝。
- GET /v1/manifest 默认公开的是无个人数据的测试配置，默认无 APK 下载。
- /v1/admin 单独管理令牌、分页报表与递增热配置；不在手机存 admin token。
- D1 私有 500 份上限、30 天计划清理；R2 冷更需单独明确启用并经授权发布验签 APK。
  发布冷更 APK 路由打开后知道 URL 者可下载该测试二进制，默认关闭。
- 使用对应账号的免费计划、实际资源限额和 HTTPS 地址；模板不含真实数据库/账号 ID、
  token、域名、签名私钥、测试报告，也未创建远程资源。先本地合成验证再部署。

本地 Python 参考实现见 [server](server/README.md)，只绑定本机，无线上数据。

## 构建和验证

复用 [0.1 工具链锁和 provisioning](../phone-bench/README.md)（Rust 1.97/Android SDK35/
NDK r27c/JDK21）。需要正确 APK 名称对应的新包签名，临时测试密钥单独放私有工作区。
在本目录运行：

    RUSTC="$TOOLS/rust/bin/rustc" native/build-native.sh host /tmp/adaptive-host
    /tmp/adaptive-host/phone-bench-host 1
    /tmp/adaptive-host/phone-bench-host 0 64 2
    RUSTC="$TOOLS/rust/bin/rustc" native/build-native.sh android /tmp/adaptive-arm64

第二命令运行默认测试；第三命令只运行小随机 bit6 场景/倍率2。
包组装使用 package.sh，环境变量与 0.1 相同，RUST_STATICLIB 指向 adaptive-arm64/libphonebench.a，
LICENSE_FILE/NOTICE_FILE 对应 native 下原文，KEYSTORE/密码由专用签名所有者控制。
源码不含归档工具链、编译产物、签名私钥或用户真机数据。

本次最终交付 APK 471,890 B，SHA256
3fc0e7867133537b4a5395501ec2e6fa36fdca5d90348f0eaf2c44b176f0d824。
签名 v2/v3、ARM64 唯一 JNI 导出、四个 ELF LOAD 16KiB 和 ZIP 对齐通过。
源码切片/独立 oracle 及 15 个配置组合/39 场景/972 时长、Rust->C JNI->Java host 配置传输验证；
Worker Fetch 本地真实 SQLite、并发幂等/500 条边界验证、配置单调、鉴权隔离；不声称线上部署。
详见 [独立审查](review/UPDATE-REPORT-REVIEW.md)、verification 原始的云端合成证据。
**没有在手机运行 0.2、安装冷更新、连接真实上报服务器或测量游戏 FPS/整机 RAM/功耗。**
