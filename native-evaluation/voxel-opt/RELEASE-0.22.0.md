# OpenCore original native preview 0.22.0

Exact packaged source commit `48f8d53a746dd6edec5626112b262257081c5ace`
on [feature/rust-native-evaluation](https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation),
tree `2021529bacda8c4c0c4e50fc8df219af49c9b890`.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.22.0-arm64.apk | 1466983 | 944be8dcc2bec22cd6a13c7ce09b44b8bace1b22b92485a2c9cfa1fce37a7c14 |
| OpenCoreNativeCore-0.22.0-arm64.zip | 1428057 | 2f8623b1551b8c7588f7be7da0c991a8a1c4f92a06f1d11f56bd4eaacc531b61 |
| Single preview JNI .so | 1178160 | f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7 |

Same exact native bytes, 74 JNI exports, previous typed ABI, and prior
247-file native source closure as signed0.21; seven identical Activity
policies, sole Launcher exported, no permissions. Version code22,
ARM64 min29 target35, same test certificate
d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6.
APK +16,384 B vs0.21; Core ZIP +2 B. File-size differences only, not
Android RSS, power, performance or frame-rate comparisons.

## Explicit interactive mode in the existing original multi-height preview

No additional Activity, no new native engine or JNI method. The original
18-section (3×2×3) read-only authored sample gains user-initiated held
movement, combination of two directions, drag to look, jump and stop. The
old exact manual movement/look/signed window transaction remains available
after stopping and after any in-flight authorized command settles. Old
one-layer editable world, original VXL1, typed and finite demo remain.

- Explicit 30/60 logical submission-pacing choice, fixed 30 Hz simulation
  in either mode, bounded catch-up (at most two steps in one chain),
  coalesced held input and look/jump, at most one owner-routed command
  chain. Late/dropped work counted, never an unbounded backlog.
- The owner invokes its exact control/draw/present sequence only after
  explicit startup and a current scope. No implicit start on resume,
  attach, or Surface callback. Idle unchanged full visual state can omit
  redundant draw/swap when exact pose/window/owner/generation/route and
  dimensions permit; old receipt becomes historical when CPU revision
  advances, not asserted as a new physical or current screen frame.
- One Handler ticker callback, monotonic time, asynchronous UI continuation,
  bounded status updates; stale/paused/blocked/fault stops admission,
  never guesses a new owner or retries a failed native action. The exact
  SurfaceHolder destruction barrier remains mandatory. A hung driver
  could cause Android ANR; no fake cleanup, forced kill or silent fallback.
- Same explicit fixed logical 160×120 / 320×240 / 512×384 input buffer.
  Android physical 4:3 view composition may scale to available screen
  space. No automatic logical resolution reduction or texture substitute.
- Actual EGL accepted submissions are not physical display, refresh rate,
  complete screen FPS or power metrics. Measured host counts do not
  establish sustained mobile FPS.

## 手机测试步骤（原创只读漫游）

正常用同一测试签名更新 APK，不要为升级先卸载旧版或清空存档；实际
安装由 Android 系统判断。首页的旧「原创可编辑区块世界」仍是可放置、
移除和手动保存的有限原型。新版「原创多高度区块漫游（只读实验）」：

1. 选择逻辑测试缓冲（建议首次160×120），明确打开 CPU 样例、连接 EGL。
2. 点「开始漫游·30档」或「开始漫游·60档」；这明确启动交互链，
   不是手机的 30/60 FPS 保证。若实际 EGL 条件拒绝，保持拒绝或
   隔离状态，不自动换路径。
3. 画面方向键按住移动，拖动画面改变视角，右侧「跳」和「停止」；
   固定30Hz模拟。停止后仍可明确手动绘制、提交或切换有界区块窗口。
4. 退场 EGL 需确认旧 owner 真正停止访问 Surface，保留 CPU 会话可
   明确继续；待搬运状态不可伪装为完成。已明确退场且无 pending
   后可关闭 CPU。该多高度样例不支持编辑/存档/模组。
5. 反馈仍为本地手工编码预览/复制。无 APK 二进制热更新，既有
   版本匹配数据-only 方案是独立测试入口。

## Verification (actual signed artifacts and final committed source)

Actual host correctness and source gates use the same existing combined native
renderer. Interactive coordinator controlled-clock707, actual366 assertions,
22 fixed steps,71 controls,23 accepted per equivalent route,49 captured actual
pbuffer swaps and940,800 exact pre-swap colors, final private RGBA+D24 and raw
pose equal. Idle 7 actual fixed steps only2 draws/2 accepted,6 exact identical
visual skips; fresh actual reference draw at later revision byte-equal.
Additional ticker/touch41, static20, actual15/7 accepted/134,400 exact pixels;
host controlled clock only, not Android touch/display timing. Prior shared
gate39/manual143 and actual 3D/legacy read-only/finite/editable regressions.
Exact 16 production Java source copies and unchanged source map/Launcher/
shared gate,17 hostile source/manifest tests.
Candidate version0.22 local legacy report shapes only; during exact
pre-release verification, unchanged Worker refused all 14 canonical
and 9 UI prospective envelopes and 9 legacy snapshot/replay reports
while local strict parsers accepted the intended shapes. Old released
70 canonical/66 UI envelopes, 588/525 hostile (including future0.23)
and 40 local triage test groups passed, plus released-only simulated
transport41576/42 local ACK tests. No new owned performance report
network route or automatic submission.

Full final committed production native/Java source, old finite/typed/legacy,
read-only streaming, editable/save/reopen, actual three-dimensional route,
manual and interactive/ticker tests passed. Independent signed artifact audit:
official same v3 signer, exact manifest with7 Activities and zero permissions,
same single ARM64 JNI74/4×16KiB native library. Independently decoded DEX
535 class definitions (all499 preceding retained, 36 additions limited to
interactive-related classes), all74 native method prototypes unchanged.
Core255 regular entries and all247 exact previous native source files,
typed library/header/licenses byte-identical. Direct read-only remote Git
source tree independently verified; both actual extracted canonical native
builds equal shipped bytes and prior0.21 native SHA above. Offline signed
cold-update eligibility catalog 0.21→0.22 accepted same package/signing/
source artifact pins, native and typed library unchanged, Android binary
update still required. No installation, remote deployment or phone proof.

Source-only experiments in later branches (multi-Y SWD2 editable JNI,
native-pack recipe bridge, real Crafter oracle, owned timing report) are not
included in this release. This is an original Rust voxel prototype,
not a Minecraft Java client, arbitrary modpack support, survival or proven
Android real-device performance.
