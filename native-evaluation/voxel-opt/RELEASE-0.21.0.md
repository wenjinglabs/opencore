# OpenCore original native preview 0.21.0

Source commit `13a0ebe8752ac1a6a88a1583b6fc0079ef52fd87`
on [feature/rust-native-evaluation](https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation),
exact Git tree `40ef0fbb5456587450ea4ac1326a4086f99fc46f`.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.21.0-arm64.apk | 1450599 | bdd749b60a370779b8b20679f026faa13077623b3ef7d0ce59e09ce4208deb91 |
| OpenCoreNativeCore-0.21.0-arm64.zip | 1428055 | 77e755a5b161b298634e578b18f3554144f421bbedc57f5c65cc16bcd52c5d04 |
| Single preview JNI .so | 1178160 | f3a1284309e0b518e1166eb46c4c587d1c61d7557ab38ea5c2955a238553a4b7 |

Version code21/name0.21.0, ARM64 API29+, target35, same original test
signer d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6.
One JNI DSO with exact old52 + new22 exports, 4×16 KiB LOAD and ZIP native
alignment, zero permissions, seven Activities with only LauncherActivity
exported. APK +249856 B and native +201376 B vs 0.20: file-size effects,
not a process-memory or mobile performance comparison. Core contains 247
exact native source files and unchanged reusable typed library/header.
The Core is not a second game engine.

## New original multi-height diagnostic

The entry “原创多高度区块漫游（只读实验）” opens an internal explicit manual
preview of 18 generated 16³ sections (3×2×3, seed41), using the same Rust
engine. It supports bounded fixed movement, look and jump operations,
signed X/Y/Z window shift with manual staged transaction and commit/cancel,
and explicit EGL attach, draw and swap. New source shares the existing
read-only/benchmark/editable exclusive process handoff, so a retained or
unverified old owner cannot silently be replaced; a parked exact 3D session
can only be explicitly resumed. The separate 0.19 original one-layer
editable demo and prior worlds remain unchanged. SWD2 multi-Y durable editor
and low-level optimizations are separate source experiments, not integrated
into this APK.

The rendering path requires an actual compatible linear RGBA8/no depth or
stencil/no MSAA default EGL surface, exact selected logical buffer and
dedicated owner thread. It never uses GLSurfaceView implicit swapping on
the new route. Private complete RGBA8+D24 frame and explicit default color
transfer are checked at exact owner/context/surface/revision sequence.
An accepted EGL swap is not evidence of a physical on-screen frame. A live
old Surface is never considered relinquished based on a timeout, and
SurfaceHolder destruction waits for no further old-thread Surface access.
Early pause revokes admission; a truly hung Android driver may cause ANR.
No physical Android install/config/presentation or battery/FPS test.

## 手机手动验证方式

1. 同一测试签名的旧版可尝试原地安装升级（不要先卸载旧版清除存档）。
   实机升级是否成功仍由 Android 系统安装器判断。
2. 在首页打开「原创多高度区块漫游（只读实验）」。选择 160×120、
   320×240 或 512×384 逻辑测试缓冲；首次建议 160×120。
3. 明确打开样例 CPU，连接 EGL，获取提交路径，绘制私有前帧，再
   点「明确 EGL 提交」。如果设备 EGL 条件不符，界面拒绝，不自动降分辨率。
4. 每次运动固定 100 ms，不自动绘制或提交；移动、跳跃、改变视角后
   需要再次绘制及提交。区块滑动须选择方向、暂存、提交或取消。
5. 退出 EGL 保留 CPU；干净的 CPU 关闭需确认 EGL 已退场且无待处理
   搬移。返回首页保留的会话只能明确继续，不自动覆盖或打开其他世界。
6. 可用首页固定分类的本地反馈；不自动联网、上传或收集设备标识。
   新版二进制需正常更新 APK；已有版本化本地测试方案是数据，不是代码热更新。

## Verification (actual signed artifacts and final committed source)

- Full exact committed native host and Java regression passed: preceding
  legacy/typed/finite, read-only and editable JNI, separate process
  save/reopen, pending/retire and same-JVM old-world isolation. Existing
  editable 1,830 +281 +88, read-only 14,696, finite/typed/slot and benchmark
  source and actual renderer gates remain unchanged.
- Multi-Y bridge: 74,158 live JNI/EGL assertions plus184 independent;
  2,709 default-transfer assertions/6 real accepted pbuffer swaps and
  115,200 exact pre-swap RGBA pixels. Info132 route 664 assertions,92 JNI
  commands,266 strict snapshots,84 malformed rejects,21 accepted pbuffer
  swaps and403,200 exact pre-swap pixels; old route 1,002 checks. Dedicated
  owner glue 314 checks,7 actual pbuffer create/destroy pairs,3 exact
  accepted swaps and57,600 pixels. Manual controller 143 actual/pure
  checks,39 cross-mode shared lease and18 static wiring checks; same
  Activity pause→focus and stale completion refused.
- Exact 13 bridge/entry source copies, full old52/new22 export-map pin,
  shared gate and manifest; thirteen hostile mutations rejected.
  0.21 canonical local feedback guard344 with56 prior released envelopes
  and280 hostile,14 prospective rejected by unchanged Worker. UI741
  assertions,57 prior envelopes and285 hostile,9 prospective refused;
  37 local triage tests, plus9 actual 0.21 legacy snapshot/replay shape
  fixtures parsed offline and refused by the pre-release Worker.
- Independent signed APK/Core audit:
  [binary and source verification](../release-021-independent-audit/results/audit.json).
  Binary AXML/DEX/ELF verified same signer certificate/public key, all400
  preceding DEX classes retained (499 total), exact old52 JNI prototypes
  and new22. ARM64 four 16 KiB LOAD segments, non-executable stack,
  actual native ZIP data offset245760. 247 exact source files
  (1,642,051 text bytes; prior native build script/export map only changed);
  prior typed24 ABI/library/header/licenses byte-identical. Separate
  read-only remote Git fetch verified exact commit and tree. Two independent
  canonical extracted source rebuilds byte-for-byte equal packaged native
  SHA-256 above. No physical phone install.
- Offline cold-update catalog 0.20→0.21 matches trusted APK/Core/source
  pins for both releases; native changed, typed ABI did not. Android
  installation remains required; no remote deployment.

This is an original Rust voxel test preview, not a completed Minecraft
Java/modpack-compatible client. Multi-Y SWD2 editing, continuous interactive
pacing and owned-EGL timing report are separate source studies, not this
APK. Existing 0.19 original single-layer editable world remains available.
No physical screen FPS, temperature, energy or phone-memory gain asserted.
