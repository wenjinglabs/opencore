# 原生 Core + Fabric Dedicated Server 宿主机功能冒烟测试

**范围：** Linux x86_64 / HotSpot 21；Minecraft Java Dedicated Server 1.21.8、
Fabric Loader 0.16.14、一个项目自写的 server-only 模组初始化探针。此次
完成了一次真实的 Core 原生启动、Fabric 模组初始化、世界命令、存档及正常
退出流程。它是功能正确性证据，不是性能基准或 Android 客户端兼容性结论。

## 源码与测试层级

生产路径钉在 OpenCore `a8c7927e55dc009cd385456c601c2d911b571b9d`。
后续公开提交 `c5d216200c580a7b04822034ad22f2d262352d68` 只增加
测试和文档，没有修改本次测试所用生产 C 路径。实际宿主驱动链接了
生产 `native/jvm_launcher.c`、Surface 及平台对象，调用
`Java_io_opencore_core_Native_nativeLaunchJvm` 进入真实
`JNI_CreateJavaVM`，再启动
`net.fabricmc.loader.impl.launch.knot.KnotServer`。Android 外层 ART/JNI
接口为宿主测试替身；Surface 未挂载。驱动、日志回调与退出清理的验证不等同于
在 Android 上运行。

以下是该实际试验的**输入与验收协议**，不是现成的一键下载、构建或运行脚本。
仓库提供探针源码；复现完整 Core 路径还需单独构建并审查等效的宿主 JNI 驱动、
日志/命令监督器和 NBT/区块存档检查器。直接用 `java` 启动加载器只能做
加载器自身的对照测试，不能替代本次 Core 路径。

## 固定输入

- Temurin HotSpot JDK 21.0.13.1+2（Linux x86_64）。宿主驱动以 NDK r27
  Clang 18、GNU 宿主工具链及 NDK JNI 头文件编译，不是手机可执行包。
- 使用操作者依法获得、同意其 EULA 的官方 Minecraft 1.21.8 **外层**
  dedicated server JAR；本次为 57,555,044 字节，SHA-1
  `6bce4ef400e4efaa63a13d5e6f6b500be969ef81`，
  SHA-256 `2349d9a8f0d4be2c40e7692890ef46a4b07015e7955b075460d02793be7fbbe7`。
  不需要 Minecraft 客户端、账号凭据、资源包或整合包。
- 采用官方 Fabric 1.21.8 / 0.16.14 server profile，核对以下 8 个 Maven
  坐标的发布者、精确字节数和摘要，确保文件是可信的软件归档、没有额外的
  classpath 或 mods 项。以下顺序即实际显式初始 JVM classpath 顺序：

| Maven 坐标 | 字节数 | SHA-256 |
|---|---:|---|
| `org.ow2.asm:asm:9.8` | 126113 | `876eab6a83daecad5ca67eb9fcabb063c97b5aeb8cf1fca7a989ecde17522051` |
| `org.ow2.asm:asm-analysis:9.8` | 35151 | `e640732fbcd3c6271925a504f125e38384688f4dfbbf92c8622dfcee0d09edb9` |
| `org.ow2.asm:asm-commons:9.8` | 73498 | `3301a1c1cb4c59fcc5292648dac1d7c5aed4c0f067dfbe88873b8cdfe77404f4` |
| `org.ow2.asm:asm-tree:9.8` | 51934 | `14b7880cb7c85eed101e2710432fc3ffb83275532a6a894dc4c4095d49ad59f1` |
| `org.ow2.asm:asm-util:9.8` | 94559 | `8ba0460ecb28fd0e2980e5f3ef3433a513a457bc077f81a53bdc75b587a08d15` |
| `net.fabricmc:sponge-mixin:0.15.5+mixin.0.8.7` | 1499194 | `01dd2b778ed5283bce6b6b07d9690d86d956b17a7103efafad47073db1599584` |
| `net.fabricmc:intermediary:1.21.8` | 746437 | `6e20d89719a0239ef93e9ee2548f1e45b61b186676d615127015474b06647395` |
| `net.fabricmc:fabric-loader:0.16.14` | 1416842 | `9ed7b7f4197153ad97d71b4b9cd9148989e8f0c600934b035ce45f3ef003efc0` |

  第 9 个显式初始 classpath 项是上述外层 server JAR，且仅一次；官方 server
  bundler 随后在内部加载其随包依赖。Loader 自身声明并
  内嵌的 `io.github.llamalad7:mixinextras-fabric:0.4.1` 是已核对的官方软件
  依赖（202066 字节，SHA-256
  `bb7042dd915cad67dc7c2ad0a4c0eabe6e097123785d7877beded6e0700f92ef`），
  不再单独添加其 JAR。本次还核对了官方八项发布者 SHA-1 / SHA-512、
  ZIP 目录及内嵌软件成员。没有引入第三方用户模组。
- 探针仅由 [AuthoredProbe.java](../../native/tests/fabric_server_probe/AuthoredProbe.java)
  和 [fabric.mod.json](../../native/tests/fabric_server_probe/fabric.mod.json)
  两个项目自写文件构成；用可信 JDK 21 的 `javac --release 21 -proc:none`
  （另设 `-g:none`、`-implicit:none`、UTF-8 与空 sourcepath）编译，
  编译 classpath 仅该 Fabric Loader JAR，检查 Java 21 字节码，打包成
  两个成员（`fabric.mod.json`、`proof/AuthoredProbe.class`）的 JAR。
  只将这一个自写探针 JAR 放到专用 server 的 `mods/` 目录。
- JVM 参数固定 `-Xms256m`、`-Xmx1024m`、
  `-XX:-UsePerfData`、`-XX:-CreateCoredumpOnCrash`、
  `-Djava.awt.headless=true`、专用 home/tmp/ErrorFile、官方 profile 的
  `-XX:+UnlockDiagnosticVMOptions`（在前）与
  `-XX:-UseBASE64Intrinsics`（在后），以及上述精确 classpath。
  Main class 为 KnotServer，游戏参数仅 `nogui`。不使用 `-javaagent`、
  `-agentlib`、`-agentpath`、动态 attach 或自动注解处理；Sponge Mixin 的
  Agent manifest 声明并未激活。这不是手机 JVM 默认参数建议。

## 复现与严格验收

1. 为每次测试创建全新、无玩家资料的专用工作目录，输入只读、输出留在该目录；
   由操作者自行确认官方 EULA。配置 server 仅绑定 `127.0.0.1`、
   `server-port=0`、`online-mode=true`、白名单及其强制检查均为 true；
   禁用 RCON、query、status，不连接任何客户端。采用种子 31415926 的显式
   classic-flat：`level-type=minecraft:flat`、`generate-structures=false`、
   `biome=minecraft:plains`，features/lakes 均为 false，层依次为基岩 1 格、
   泥土 2 格、草方块 1 格，structure_overrides 为 `minecraft:villages`。
   view/simulation distance 均为 3。不要省略显式 generator-settings，
   不要关闭 online-mode，也不要启动公网服务器。
2. 通过 Core JNI 驱动启动，不从普通 Java 进程模拟该回调。必须先观测到真实
   Fabric Loader / Minecraft 版本、唯一 READY、下列**精确五项**模组身份及版本：

   | Mod ID | 版本 |
   |---|---|
   | fabricloader | 0.16.14 |
   | minecraft | 1.21.8 |
   | java | 21 |
   | mixinextras | 0.4.1 |
   | opencore_authored_probe | 1.0.0 |

   探针只验证身份、环境、JDK feature 与工作目录并写出新文件，不改变游戏
   玩法。初始化从 Core 日志回调只报出一次
   `OC_CORE_FABRIC_AUTHORED_PROBE_OK`；必须同时存在唯一新建的
   `opencore-authored-probe.marker`（CREATE_NEW，不覆盖），其完整 ASCII
   内容如下（每行 LF，末尾亦为 LF）：

   ```text
   schema=1
   mod=opencore_authored_probe
   mod_version=1.0.0
   loader=0.16.14
   minecraft=1.21.8
   environment=SERVER
   java_feature=21
   ```

   不以两种日志信号的传输先后作为游戏成功判据，须两者与文件均成立后才能
   发送第一个世界命令。没有玩家登录；对回调、异常、进程退出和超时分别监督。
3. 在这个专用测试世界按顺序从 server console 执行：

   ```text
   forceload add 0 0 15 15
   tick sprint 40
   fill 1 100 1 3 100 3 minecraft:stone
   setblock 2 100 2 minecraft:dirt
   execute if block 1 100 1 minecraft:stone if block 2 100 1 minecraft:stone if block 3 100 1 minecraft:stone if block 1 100 2 minecraft:stone if block 2 100 2 minecraft:dirt if block 3 100 2 minecraft:stone if block 1 100 3 minecraft:stone if block 2 100 3 minecraft:stone if block 3 100 3 minecraft:stone run say OC_CORE_SERVER_MARKER_OK
   save-all flush
   stop
   ```

   检查实际命令确认、物块条件标志、保存和停止。退出后再独立读取关闭的
   存档：核对显式世界生成配置和种子、DataVersion 4440；对目标区块 section 的
   4096 个索引执行有效性检查，并对 9 个坐标逐个断言中心为泥土、其他 8 个为
   石头，方块状态 properties 为空。只在 Core 原生启动返回 0、宿主驱动的
   JNI 引用/借用及工作目录、标准输入输出、Surface 清理达到预期后记为 PASS。
   宿主驱动特意返回 42 表示该校验结束，并非游戏退出码 42。

## 实际结果与边界

本次单次真实宿主流程记录为 **PASS**：

- 两种 pre-command 信号和 CREATE_NEW 精确探针标记成立；5 项版本身份
  检查通过，首个世界命令之前执行的命令数量为 0。
- 7 条世界命令完成，存档检查 9/9 位置符合预期；section 4096 个索引和
  显式 flat 世界配置通过；未见玩家加入，playerdata 为空。
- Core native launch 返回 0，宿主测试驱动按约定退出 42，stderr 为空，
  正常保存/停止并恢复宿主状态。官方服务出现一条 auth-key 获取失败日志；
  未绕过在线验证，且 loopback 配置不是网络隔离或认证可用性的证明。

这里的 `tick sprint 40` 只是推进功能测试所需 tick，**不计算 TPS 或 FPS**。
一次宿主功能 PASS 不能代替 ARM64 真机、Android ART、客户端渲染、
整合包或任意第三方模组测试；没有实际游戏 FPS、功耗、内存、热稳定性、
FCL 对比或网络隔离结论。项目不分发游戏、官方/第三方 JAR、客户端 assets、
存档、原始日志或任何凭据；复现所需合法软件由测试者自行准备。
