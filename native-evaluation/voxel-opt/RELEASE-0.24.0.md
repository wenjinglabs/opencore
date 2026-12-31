# OpenCore original native preview 0.24.0

Exact packaged source commit 3853c6fab0449f87758a3fe735b765ec831a0903
on [feature/rust-native-evaluation](https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation),
tree 808b76277d5652da8545c21bf9bcb6b219698bb0.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.24.0-arm64.apk | 1794663 | 094d43352c5c072d3221261594df71136cb8f6138b35a1a997a087c6e439ae36 |
| OpenCoreNativeCore-0.24.0-arm64.zip | 1630942 | 7cbdb3dc96cfecca995b4a9bf0ca22128b64045c1c6fa7879b01d2cf68ad9834 |
| Single preview JNI .so | 1456488 | 8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1 |

Same native bytes, original Rust algorithms, 100 JNI prototypes, eight
Activity policies, previous typed-control ABI24 and 272-file exact native
closure as signed 0.23. Version code24, min API29 target35 ARM64 GLES3,
same v3 test certificate d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6,
sole Launcher exported, no permissions, one DEX/DSO. APK file size
unchanged; Core archive +4 B. No phone memory or speed claim.

## Optional continuous interaction in existing editable SWD2 mode

User explicitly starts fixed 30 Hz simulation; hold a direction / diagonal,
drag to look, jump, stop. One owner, one in-flight sequence, one bounded
main ticker. Overdue complete steps dropped/counted, never queued catch-up
or secretly reduced resolution/quality. No automatic edit, save, start,
world move, retry or owner replacement. No second engine.

Stop returns to the manual controls only on exact current visit/scope
authority. Stop during pending work requires explicit fresh render and
accepted receipt before a deliberate one-use edit. Stop after quiescent
accepted current frame can retain that exact frame authority. Neither
case automatically removes/places material. The earlier single-step
controls, fixed signed window stage/cancel/separate commit, retired-only
manual save/reconcile/close, distinct dirty and clean-obstruction consent,
private SWD2 file, and old VXL1/SWD1/typed/finite NWP1/read-only activities
remain. Focus/resize/retirement/driver failure revokes admission,
actual SurfaceHolder owner barrier remains mandatory. A stuck driver can
still cause ANR, no assumed teardown.

## 手机测试步骤

保持同一签名正常覆盖安装，勿先卸载或清空存档；Android 系统最终
决定能否安装。打开首页「原创多高度可编辑世界（独立 SWD2）」。
首次保持已验证默认种子 −193721、中心 −101/−2/99、局部脚坐标
8.2/16.001/12.2，明确选「0 缓存渲染」，选「创建新存档（仅空）」。
已存在则显式「明确打开现有」而非重建；选160×120，连接 EGL，
「获取提交路径并刷新」。现在可点「开始交互 · 30Hz 仿真」，画面
左下长按方向、拖动画面转向、右侧跳跃/停止。30Hz是固定模拟节拍，
不是保证屏幕FPS。停止交互后方可单独选择材料和移除/放置；先等待
当前动作结算，必要时点「刷新画面（一次）」，让原生确认新的画面
收据，然后刻意按一次编辑。未命中不会自动再试。要保存，先
「退出 EGL（保留编辑）」再「明确保存」，确认干净后「关闭干净 CPU」。
返回菜单可继续进程保留的编辑，杀进程可能丢失未保存内容。若受阻，
保留文件和所有权，按实际提示处理，不自动清理。

无完整 Minecraft Java客户端、整合包或通用模组支持。新有限物品
F256和原生冷路径 A/F 性能诊断、整进程采样、遥测部署仍是另行
隔离源候选，未集成 .24。正式预览仍为本地手工反馈，不自动上传或
二进制热更新。

## Verification (host, not physical phone)

Exact production delta37 paths (34 version-local and3 interactive UI);
74 Android Java sources independently frozen; pre-sign SDK35 D8 release
692564 B SHA c1c71dc422af6fb27340643749abe42c91f859ba82e3bf020e80318e14e5f638.
Actual signed APK whole DEX byte-identical to the independent compiled
reviewed source; previous617 classes retained,25 exact additive,642 total,
100 old JNI prototypes exact. Official v3 signer/public key, 8 Activity
typed AXML unchanged except version24, zero permissions, native offset
311296 stored at16KiB, 4 ARM64 16KiB aligned PT_LOAD and native bytes
identical signed 0.23. Full previous actual committed Java14 legacy and
streaming/route host gates passed on the same existing verified native.
New editable continuous coordinator SDK old199 fake+141 actual,
new202 fake +22 actual31 JNI,2/2 EGL,6 actual draws/swap/1 deliberate
edit; actual touch19 and synthetic touch21, prior actual manual player103
and launcher63. Source exact base pins and 5 altered-base refuses;
no Android touch latency, compositor or actual hardware throughput.

Local version candidate tests: 533 canonical draft assertions,98 earlier
accepted and14 actual .24 denied,784 hostile. UI1008 with84 prior
accepted and9 current candidate denied/651 hostile. Local triage46;
nine actual candidate Java legacy snapshot/replay valid offline but
current exact released .23 Worker payload/envelope refusals, actual6
candidate corpus reports likewise denied and95 host corpus checks.
Worker8/8,12 prior .22/.23 host terminal accepts,98 prior coded/14 actual
.24 denied,72 owned-kind refuses. Separate local strict audit also
denies 29 actual .24,29 future .25,117 mismatches,252 owned and28 phone
metrics raw/wrapped/relabelled with zero denied DB calls; no deployment.
Released-only simulated transport41661/58 local ACKs. No actual network.

## Final artifact and update gate

Two canonical builds in separately extracted source directories completed;
all 272 native source inputs and both complete ARM64 DSO outputs matched
the signed Core/APK bytes exactly. The Core has 280 deterministic regular
entries, prior typed-control ABI24, licenses and headers unchanged.
Independent QA and separate review each passed the final actual signed
pair gate, with fresh public bare source verification. The independently
compiled 692564-byte DEX is byte-identical; all617 prior classes kept,
25 added, none removed. See [final audit](../release-024-candidate-gate/FINAL-AUDIT.md).

[Offline cold-update catalog 0.23→0.24](../native-preview-update-catalog/results/actual-023-to-024.json)
passed exact former/newer pair, monotonic version and common signer.
Preview native and typed control binary unchanged. Android normal
install/update required, no deployment or hidden executable updates.
No physical installation, gameplay FPS, phone memory or energy claims.

