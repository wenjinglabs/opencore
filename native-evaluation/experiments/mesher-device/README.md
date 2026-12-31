# 第四轮：ARM64 实际链接与自适应分流评估

固定历史 Starling MIT 源码 97dd36553a67cbd7af3038603464f7725b9efaa0。
云端因重置重新获取官方 Rust 1.97.0（含两种目标标准库）与 NDK r27c，
四个归档均通过已有 SHA-256 与大小锁。编译检查前进到真实 Android
API 29 ARM64 链接；未运行物理设备、完整游戏或 GPU。

## 可在设备测试的两个 CLI

- [Padding](padding/README.md)：真实 Android ELF PIE，4,422,232 B，
  SHA256 `a0659f998f2fa440b8f65305d2513d871db873457228f95bade6e8491db050f4`。
  7,680 个正确性 case 和 72 组 host A/B 样本通过。
- [Sides 三臂](sides-android/README.md)：525,816 B，
  SHA256 `4748d4d7e23b1c99e38472607edae38224372400e6dd3db24a56c9925e1a149b`，
  host 2,427,568 个 fixture triples 通过。两种 CLI 的四个 PT_LOAD
  均为 0x4000，对象架构/PIE/Android linker 校验通过，未在手机跑过。
- 合并分发 ZIP（不入 Git）：1,502,211 B，
  SHA256 `3c09f577ad81272b27bb012fad8c7030b34f011a70fd6a02bc1de733fbe03f47`。
  仅含这两个 CLI、说明、许可证和校验脚本。未包含游戏、资产、密钥。
  [使用说明](使用说明.txt)。Sides CSV 可用此处的 validator 进行额外验证。
- Padding 报告严格校验字段、重复键、大小、时间预算、输出摘要等，
  显式校验不依赖 assert；40 个无效报告全部拒绝且无部分 stdout，
  Python -O 不会绕过核心校验。报告结构验证不是可信设备身份认证。

## 实验候选

1. [结构化绘制自适应](sides/README.md)：D1 / D3 各 360 组四臂
   对照。D3 纯单 pass 对 B +0.88%，mixed uniform 对 C −16.38%，
   但 every-heavy 对 C +19.06%，empty +43.75%，分组材质较多 +17.79%。
   两个构造均未过无明显退化门槛；保留 B/C 为独立真机候选。
   两个候选各 25,559,040 mask、574,992 camera/mirror、504 convenience、
   147,456 malformed release cases 精确一致；D1 另 26,214,400 任意端点。
2. [超大压缩稀疏成功缓存](packing/README.md)：保持同一 96 KiB TLS，
   位图占用前 171 个 record 槽、仅缓存成功 record；失败输出 FULL
   不重复 pack。8192 late-success 对前版调用数10,241→8,192，冷 CPU
   配对 −29.72%（13/16 wins）；32768 late cold −5.92% 噪声较大。
   仍比原版慢约 20% 的两种大冷成功负载，且全成功超大输入有额外重复
   pack，所以不默认启用。原先单尾 spill 容量和增长重分配反例仍通过。

以上都是独立实际源码提取的合成测试、非整游戏性能结论。
许可证/通知随分发包保留；固定源码来源和许可证核验见各子目录。

冻结稀疏压缩 SHA `33d502787de69ada74ae4b01bdb60c54f206ec7bb04b8d13a720ee916b6cf86f`：
独立 2,704 个布局、24,642,224 个四边形逐字还原、1,632 次拒绝容量保持，
244 个新超大输出精确容量验证，TLS 峰值 4,096 records；覆盖 43,017
quad、bit/slot 边界、32,768 flags 边界、短 tint 和缓存耗尽。
