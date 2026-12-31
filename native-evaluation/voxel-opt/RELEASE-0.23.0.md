# OpenCore original native preview 0.23.0

Exact packaged source commit `9a98a27664ed1f3fda821f0c74c7e83af2b0d9cf`
on [feature/rust-native-evaluation](https://github.com/wenjinglabs/opencore/tree/feature/rust-native-evaluation),
tree `138f92a72fa4a4091a1fd039cd8a8a9d9ec3fe4d`.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| OpenCoreVoxelPreview-0.23.0-arm64.apk | 1794663 | 7af1a81561bfb30dfe54951ca1c1cb3e3e2df479a70108a608b78abf0ef61467 |
| OpenCoreNativeCore-0.23.0-arm64.zip | 1630938 | f5e1bd6d679044d7e8a1660fba98f827d5c496624c30cc56bc59a809f5626435 |
| Single preview JNI .so | 1456488 | 8fc741581c7c91e31797b8091a76c6796f6a03f3e156ab8247fcfc76629ba1c1 |

Original Rust game engine prototype, not a Minecraft Java client or a generic
Java/Fabric/Forge modpack runner. JNI100 = previous exact74 plus approved
new editable SWD2 26. ARM64 minimum29 target35, version code23, GLES3.
Same trusted test certificate
`d7675c29f28d59e09f9185dcc945882fb328ae78d8f37bca4d4186fcf992a2e6`,
one DEX, one stored preview DSO, eight Activity definitions, sole Launcher
exported, no permissions. 0.23 increases APK by 327,680 bytes, preview DSO
by 278,328 bytes relative to 0.22 and Core ZIP by 202,881 bytes.
Those are file-size changes, not process RSS, power or phone timing.

## New independent original multi-height editable SWD2 mode

- Explicit seed, signed center X/Y/Z and finite local foot coordinates,
  one of three renderer/budget profiles, one declared independent private
  SWD2 slot. Create only if empty; open only the existing exact saved state.
  Never import, migrate, delete, overwrite or auto-recover earlier
  VXL1/VXS2/SWD1 worlds. Old read-only multi-height interactive mode and
  earlier editable, typed and finite demo entries retained.
- Exactly 18 resident hot sections (3×2×3). Same single original controller/
  scene/renderer algorithm. Explicit one-step movement/look/jump and
  at most one refresh per requested action. Seven original material choices;
  placement/removal only through deliberate one-use ray edit after a
  current exact draw and accepted swap receipt. No automatic placement,
  motion, loop, save or arbitrary mod code.
- Bounded signed stage (at most18) followed by separately explicit commit
  or cancel. Retired owner only may save/reconcile/close with exact
  durable-operation/scene/delta stamp; no automatic resume write or
  ambiguous retry. Unchanged primary if discard confirmed; partial/
  uncertain actual teardown keeps the old lease blocking takeover.
  Separate one-use confirmation for dirty/blocked discard and clean
  close obstruction; actual repaired obstruction still requires close.
- Explicit fixed logical 160×120,320×240,512×384; physical composition
  separate. Owner/SurfaceHolder barrier always drains actual owner before
  return. No implicit Android frame swap, no assumed mobile GPU/FPS.

## 手机测试（原创双层 Y 编辑）

1. 正常覆盖安装同一测试证书的 APK；不要为了升级先卸载或清存档。实际
   安装由 Android 系统决定。首页「原创多高度可编辑世界（独立 SWD2）」→
   「打开多高度编辑世界（选择参数）」。
2. 初次保留已验证示例种子 −193721、中心 −101/−2/99、局部脚坐标
   8.2/16.001/12.2，选择「0 缓存渲染」；明确「创建新存档（仅空）」。
   已保存时用原种子和合法位置「明确打开现有」，不会自动重建。
3. 首次选择160×120 →「连接 EGL」→「获取提交路径并刷新」。方向、
   转向、跳跃为单次操作；选择材料并等当前明确画面核验，再按
   「移除瞄准方块」或「放置所选材料」，一次仅尝试一次。实际未命中
   不补执行，不把旧画面当作当前收据。
4. 保存先「退出 EGL（保留编辑）」→「明确保存」；核对状态后才可
   「关闭干净 CPU」。返回菜单时可继续本进程保留的编辑；被系统
   杀进程可能丢失未保存的内存编辑。若文件或退场受阻，保持隔离、
   不自作主张恢复；只有明确确认才丢弃对应未保存内存，已有文件保留。
5. 反馈/诊断仍按用户主动本地复制方式；没有自动数据上报、二进制
   热更新、账户、Minecraft Java 客户端/ modpack 或真实手机测速。
   旧只读多高度交互入口保留可体验连续移动，新的编辑入口目前为单步。

## Actual verification (host, not physical Android)

Independent full source composition: exact54 production paths, 73 Java
sources (61 prior,12 additive) with separately frozen hashes, actual
compiled release DEX670952 B SHA804febbdeab7a1c101c6f8a27c2ab2e73e5347ab63d225e8babe4901ec0c8e5b
byte-identical to independent reviewed pre-signing DEX. 617 exact class
definitions (all535 prior retained,82 approved additive), 100 precise
JNI JVM declarations and dynamic exports, no host/test/observer helpers.
Official same v3 signer/public key, 8 member APK, one native stored offset
311296, 4 ARM64 PT_LOAD at16KiB, no executable stack/license change.

Fresh committed native source: actual SWD2 37912 predicates,24 exact
RGBA+D24 frames (460800 pixels),20 accepted pbuffer submissions (384000
exact color),3 stamped edits,4 abrupt subprocess cuts; independent4034
three-config checks and exact57,600 pixel, same-JVM older SWD1/read-only
and legacy file/pose/palette unchanged. Complete prior native/Java/finite/
typed/old read-only gates. Actual coordinator199 fake/141 actual,
23,138 pure form/one-shot intents,103 actual player flow and63 launcher
retained/resume/rollback cases; individual controls/amber material/stages
and retired save/close verified. Old read-only interactive regression
on actual new additive owner/gate: 707/366/49 accepted swaps940800 pixels,
idle exact7 steps with2 draws2 accepted, ticker41/15/7 swaps134400 pixels.
No display/physical FPS claim from accepted pbuffer submissions.

Final local version0.23 candidate shapes: 470 canonical assertions,
84 earlier accepted and14 actual candidate envelopes denied;686 hostile.
UI919,75 previous and9 exact candidate envelopes denied/588 hostile.
43 offline triage;9 actual Java .23 snapshot/replay accepted offline
and denied payload+envelope by unchanged source Worker .22,6 exact .23
host corpus reports likewise individually refused;92 actual corpus
checks, two exact read-only pixel traces. Eight local SQLite/Worker tests
and 63 owned-EGL kind refuses (no deployed version or endpoint), simulated
released-only transport41619/50 local ACK/error bodies. No automatic data
collection or upload.

## Exact Core/source and offline update eligibility

The actual Core ZIP contains 280 deterministic regular entries and 272
exact bounded committed source texts (1,807,149 bytes); 245 prior source
files unchanged plus two narrowly reviewed build/map changes and 25 fixed
generator dependency additions. Separate typed-control ABI24, library,
header and license bytes are unchanged. Native exact equal to the signed
APK. Two separately extracted actual canonical A/B builds both completed
and reproduced byte-for-byte the shipped ARM64 native library above.

Independent public bare read-only fetch plus connector verified the exact
remote source commit/tree. Independently frozen reviewed source and
signed APK/Core gate passed in two reviewers; see
[final audit](../release-023-candidate-gate/FINAL-AUDIT.md),
[approved class list and source pins](../release-023-class-allowlist/README.md)
and canonical build instructions. Absolute private build paths or compiled
APK/libraries are not committed.

[Offline cold-update catalog 0.22→0.23](../native-preview-update-catalog/results/actual-022-to-023.json)
passed exact older/newer APK/Core source, same signer, monotonic versions,
API29/ARM64. Preview native changed, typed-control binary unchanged.
Android normal install/update still required. No deployment, hidden code
download, silent update or phone installation performed.

**Scope limits:** host correctness and ARM64 compile/sign/rebuild only;
no measured Android frame rate, peak phone memory, temperature, battery
energy or FCL comparison. Independent experimental optimizations of cold
admission and shared code footprint are separately measured/reviewed and
not selected as production defaults in this version. Native finite 3D
crafting/inventory and continuously interactive editable controls remain
separate source candidates, not advertised as this release functionality.
