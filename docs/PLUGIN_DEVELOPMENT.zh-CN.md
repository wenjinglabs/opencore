# 嵩序启动器插件开发

本文对应嵩序启动器 0.2.9 的工具清单和 OpenCore 插件 API 1。开发者先看自己需要哪一种接入方式。

| 目标 | 入口 | 是否需要编译 Android 工程 |
| --- | --- | --- |
| 添加按钮、检查安装状态、打开指定页面 | [下载 JSON 示例](../opencore-plugins/src/test/resources/instance-check.json) | 无需编译 |
| 开发自己的 Android 宿主，决定插件可以调用哪些功能 | [opencore-plugins](../opencore-plugins) 和 [opencore-agent](../opencore-agent) | 需要 |
| 移植 MITE 一类的独立运行引擎或旧版游戏 | [运行引擎接入要求](#engine) | 需要先确定引擎与宿主之间的接口 |

## 十分钟试跑

1. 保存 [instance-check.json](../opencore-plugins/src/test/resources/instance-check.json) 的原始内容，传到手机。GitHub 上请使用下载原始文件按钮，避免保存成 HTML。
2. 在「插件 → 导入 / 上传」选择文件。预览两个权限，点「安装到本机」。本机试跑不提交市场。
3. 在「已安装」打开「开玩前检查」。第一个按钮读取游戏数量，第二个按钮根据下载失败数返回提示。两个按钮都不需要进入游戏。
4. 在编辑器中修改名称和说明。发布自己的作品前，换成独立的 `id`。相同 ID 更新时保持作者和发布渠道，调高整数 `version`。本地试验和市场正式版建议使用不同 ID，防止本地安装的作者标识与市场作者不一致。
5. 准备发布时，在导入预览里选择公开上传，等待审核。请勿写入账号、访问令牌、密钥、日志或个人目录。

插件为 UTF-8 JSON，最大 65,536 字节。`api` 固定为整数 1。ID 以小写字母开头，后面可用小写字母、数字、下划线和连字符，全长不超过 48。嵩序保留 `demo-` 前缀。每个插件允许 1 至 16 个按钮，每个按钮使用 `steps` 或 `script` 其中一种。脚本支持条件、标量和受限工具调用。详见 [语法与生命周期](PLUGINS.md)。

## 宿主开放的 22 个工具

工具名由宿主注册。其他宿主可以提供不同的集合。下表中「实例」表示支持可选参数 `{"instance":"实例 ID"}`。省略时选择最近玩过的已安装游戏，找不到则使用首个已安装游戏。传入不存在的 ID 会停止执行。

| 工具名 | 范围 | 返回值或动作 |
| --- | --- | --- |
| `library.summary` | 全局 | 已安装游戏数 `count` |
| `downloads.summary` | 全局 | 进行中 `active` 和失败数 `failed` |
| `device.storage` | 全局 | 可用空间 `freeMiB` |
| `device.memory` | 全局 | `totalMiB`、`availableMiB`、`pressure`、`heapMiB` |
| `runtime.status` | 全局 | 当前进程已知的运行库计数 `ready`、`corrupted`、`downloading` |
| `game.last` | 全局 | 最近一次运行的 `status`、`instance`、`heapMiB` |
| `instance.list` | 全局 | `count` 和实例 ID 列表 `instances` |
| `instance.info` | 实例 | 版本 `minecraft` 和加载器 `loader` |
| `mod.list` | 实例 | 模组文件名 `files` 和 `count` |
| `mod.config.files` | 实例 | 配置文件名 `files` 和 `count`，不含配置内容 |
| `game.health.check` | 实例 | 只读检查结果 `issues` 和 `count` |
| `game.crash.diagnose` | 实例 | 诊断结果 `code`，不含原始日志 |
| `game.startup.last` | 实例 | 最近启动阶段 `phase` 和耗时 `elapsedMs` |
| `library.open` | 全局 | 打开游戏库 |
| `downloads.open` | 全局 | 打开下载管理 |
| `diagnosis.open` | 全局 | 打开启动诊断 |
| `settings.open` | 全局 | 打开设置 |
| `resources.open` | 全局 | 打开资源市场 |
| `favorites.open` | 全局 | 打开收藏 |
| `install.open` | 全局 | 打开安装页，由用户选择版本 |
| `mods.open` | 实例 | 打开模组管理 |
| `instance.launch` | 实例 | 请求启动已安装的游戏，用户每次确认 |

将页面跳转和启动请求放在最后一步。脚本可用 `function device.memory` 访问函数接口。用 `agent tools`、`agent functions` 和 `agent audit` 分别看本插件获准的工具、函数别名和本次执行的调用记录。授权从所有分支的实际调用推导。插件不会自动连接 AI 服务。宿主可以在 [Agent 会话](AGENT.md) 中接入自己的模型或 MCP 客户端。

启用中的插件可在作者一致、版本更高且权限没有增加时热更新。新增权限需用户确认。版本切换会关闭旧会话，已发生的外部操作不会撤回。可回退到上一版。

## 在 Mac 上构建宿主依赖

仅制作上面的 JSON 时可以跳过这一节。使用 Git 克隆工作区，保留 Git 元数据供分发核查脚本使用。按 [构建说明](../README.md#构建与测试) 安装 JDK 21、Android SDK 37、NDK 27.0.12077973、CMake 3.22.1、Rust、cargo-ndk 和 Python 3.11 以上版本，配置 `ANDROID_HOME` 与 `JAVA_HOME`。

```sh
git clone https://github.com/wenjinglabs/opencore.git
cd opencore
rustup target add aarch64-linux-android
python3 scripts/publish_android.py --abi arm64-v8a
```

构建 x64 模拟器包时先安装 `x86_64-linux-android` 目标，再把 `--abi` 改为 `x86_64`。选择 ABI 以 Android 目标设备为准。首次构建需联网，依赖已缓存后可加 `--offline`。Windows 上可用 `python` 执行同一脚本。

脚本运行 Agent 和插件单元测试，构建 7 个模块，逐个检查 AAR 或 JAR、POM 和 Core 原生库架构。依赖写入本地的 `build/host-maven/<ABI>`，可用 `--repository` 指定其他目录。不同 ABI 应使用不同目录。构建完成后会打印一条 `-Dmaven.repo.local=...` 参数，在宿主执行 Gradle 时传入它。宿主的依赖仓库需要包含 `mavenLocal()`、`google()` 和 `mavenCentral()`。

```kotlin
dependencies {
    implementation("io.opencore:opencore-plugins:1.0.0")
}
```

依赖关系为 `opencore-plugins → opencore-agent → opencore`。这里的 1.0.0 是本地构建坐标，多个提交可能相同。请记录 `git rev-parse HEAD` 和 ABI，使用同一提交构建的整套模块。脚本不向 Maven Central 上传内容。

<a id="engine"></a>
## 运行引擎接入要求

当前 API 1 无法安装引擎。它没有导入任意 JAR、DEX、动态库、替换游戏主类、指定类路径或修改 JVM 参数的能力。`install.open` 和 `instance.launch` 分别指向现有安装器和已安装实例。OpenCore 现有标准安装请求支持 1.20.1 起的现代版本。仅拿到插件源码不能使旧版游戏兼容。

以 MITE 为例，先请适配者提供一份**不含游戏本体、密钥与私有数据的接口说明**。

| 项目 | 核对内容 |
| --- | --- |
| 版本与形态 | 目标 Minecraft 版本、加载器及补丁版本，属于普通模组、独立加载器、独立 APK 还是自定义运行引擎 |
| 依赖 | Java 版本、图形和输入接口、JNI 库与支持的 Android ABI |
| 安装 | 资源来源与分发授权、校验规则、本地导入方式、实例和存档目录隔离 |
| 运行 | 主类、类路径约束、必要参数类别、窗口创建、触控、暂停恢复及退出回收 |
| 验收 | 一份可复现的无敏感信息启动记录、支持的设备、崩溃返回方式与升级回退步骤 |

若依赖独立引擎，需要先在 Core 和宿主实现受信任的适配器，按版本和 ABI 做兼容性测试。通过验证后，才考虑让市场条目选择该适配器。该流程是接入建议，目前没有开放 `engine.install` 或 `engine.launch` 工具。
