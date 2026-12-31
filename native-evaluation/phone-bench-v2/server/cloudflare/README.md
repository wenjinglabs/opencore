# Cloudflare Workers + 私有 D1：手机基准上报和更新清单

这是可部署源码，**未代表你创建 Cloudflare 资源或发布**。一个 Worker 提供同源的更新清单、报告接收与单独的管理接口。不用公开存储桶、第三方分析 SDK 或把手机报告放 GitHub。

### 本地自测（不需要 Cloudflare 凭据）

在本目录执行 `node --test test/worker.test.mjs`；需要 Node 24+ 和 Python 3，测试复用上级目录的合成 fixture。测试执行 Worker 的 Request/Response 入口、真正的 SQLite 迁移及收发 SQL，用适配器代替 D1；R2 是本地替身，不等于上线验收，不需要登录。也可用官方 Wrangler 本地模拟器配合 `wrangler d1 migrations apply opencore-bench-private --local` 和 `wrangler dev --local`（仅本机）进一步核验。不要把手机连到本地明文 HTTP。

### 部署（以下动作由服务所有者选择执行）

1. 选定自己的 Cloudflare 账号/空间，检查 Workers/D1 计划及限额，安装官方 Wrangler CLI，`wrangler login`。从本目录运行 `cp wrangler.example.toml wrangler.toml`。
2. `wrangler d1 create opencore-bench-private`，填回实际 `database_id`；保留绑定名 `DB`。使用未占用的 Worker 名称，以免覆盖已有 Worker。配置模板不含任何真实域名、账号或密钥。
3. `wrangler d1 migrations apply opencore-bench-private --remote`，确认是新建的专用 D1；`wrangler deploy`。尚未配置令牌时写入/管理接口拒绝工作，配置清单可读。用部署回报中的**真实 HTTPS 源站**，不要猜名字。
4. 分别执行 `wrangler secret put REPORT_TOKEN` 和 `wrangler secret put ADMIN_TOKEN`，按不回显的提示粘贴**不同的**强随机值（24–1024 个 Bearer-safe 字符）。先在密码管理器生成，勿写在源码/命令参数/清单/聊天。报告令牌只交给测试设备；管理令牌绝不放手机。只有 REPORT_TOKEN 不能下载报告或改配置。轮换后在手机设置更新报告令牌。
5. 手机同一「自主服务器设置」中填：
   - 更新清单：实际 HTTPS 源站 + `/v1/manifest`。
   - 报告接收：同一源站 + `/v1/reports`，令牌填 REPORT_TOKEN。默认手动。先快速测试、点「上报」，收到确认后再考虑勾选自动。未设置域名不会发往任何预设地址。
6. 在受信服务器/管理终端取批次：`GET /v1/admin/reports?limit=20`，Authorization 头用 `Bearer <ADMIN_TOKEN>`。返回受限摘要（UUID、收取时间、quick/full）和 `next_cursor`。把下一游标放 `?after=<UUID>`，每页最多 50；按 UUID 排序、**非时间顺序**。要查看完整单份数据用 `GET /v1/admin/reports/<UUID>`。令牌不要放 URL。仅单个管理主体：多租户环境不适用。

### 更新

默认 `GET /v1/manifest` 返回 `{"schema_version":1,"config_version":1,"case_mask":511,"work_multiplier":1,"latest_version_code":2}`。它不含报告地址、令牌、代码或 APK。使用管理令牌 `PUT /v1/admin/config`，请求为 `Content-Type: application/json`，例如：

    {"config_version":2,"case_mask":2,"work_multiplier":2}

只接受严格递增配置版本、1–511 的场景位掩码、1–4 倍操作数。手机检查后确认应用，影响下次测试。恢复旧参数也需更高版本；服务重启不影响 D1 里的配置。管理接口**不能**远程改变上报目标、上传脚本、更换原生代码或发布新 APK。

冷更为可选独立流程：先拿到与已装版本同包名、**同签名**、更高 versionCode 的成品，先做 `apksigner verify --print-certs` 并核对签名，记录实际 APK SHA-256。上限 32 MiB。运维人员绑定一个**私有** R2 桶 `RELEASES`，不启用公有 r2.dev 域名。只写专用对象键 `opencore-bench/releases/v<VERSION>/<sha256>.apk`，不改变桶的访问权限。R2 自定义元数据必须有 `sha256`（64 位小写摘要）与 `version`（十进制 versionCode）。验证对象完整性后才在 Worker 的 vars 显式配置字符串 `APK_ENABLED="true"`、`APK_VERSION`、`APK_SIZE`（实际字节数）与 `APK_SHA256`。可省略 `RELEASE_PREFIX`；如设置，只接受固定的 `opencore-bench/`。配置错误时拒绝冷更，而非降级为桶根目录读。仅在冷更明确启用且配置合法时，清单请求额外对这一对象执行一次 R2 HEAD；缺少对象、长度或元数据不符、配置无效或 R2 查询失败时仍返回独立的热更配置（不含 APK 地址）。实际下载重新检查对象；校验只代表当时的对象元数据，不保证之后仍可下载。HEAD 会计入 R2 读取次数。默认不绑定 R2、不返回下载地址。此开关启用后，**该签名 APK 在 Worker 的指定 URL 可供知道地址的人下载**；下载路由不列举、不修改、不删除桶内对象，只读取当前配置的唯一键；旧版本、任意外部路径与查询参数均不能选取对象。发布后禁用开关可停止新的下载，但不能收回已经下载的副本。Worker 校验对象长度和发布方写入的元数据，不对下载流重算哈希，不把元数据当成内容证明。R2 绑定本身不是对象前缀级 IAM 权限；需要硬隔离时应绑定专桶。Worker 不接收上传。Android 客户端仍检查大小、哈希、包名、签名和版本，并由系统安装器请求授权；不会绕过确认、不会动态执行 DEX/so。先发布并实际验证 APK，再公开清单；不要将签名私钥传入 Worker。

### 收集范围与运维边界

- 报告信封、UUID、四种 ACK/409 等规则同上级 README。当前 app schema2 的字段白名单/配置/样本校验；Worker 不接受额外字段、不保存 HTTP 头、IP、令牌或访问日志。报告以明文写入你专属 D1；可访问 D1 的账号成员能看到机型和性能数据，云服务/上游网络仍可接触网络元数据。数字仅接受 JS 可安全表示的整数；实际测试数据在此范围。无设备 ID，上传行为不等于硬件远程证明。
- 一个请求最多 128 KiB；D1 逻辑存储最多 500 份（达到上限返回 507，已存相同 UUID 仍可重试），每日 UTC 03:13 定时清理超过 30 天的数据。停用计划任务会停止自动清理。UUID 幂等在保留期内有效；D1 平台备份/恢复窗口与应用删除不同。
- 不保证零费用：容量/行数限制不等同于网络请求、重复鉴权或 CPU 的计费上限。验证账号计划、用量告警/访问限速；必要时在边缘阻止滥用、撤销泄漏的测试令牌。R2 不启用就不需要它。对于共用令牌被泄漏等情况，不应把它当作公网多租户系统。
- 本地测试不验证线上域名、账号权限、免费配额、远端 Cron、R2 出口或 Android 真机升级。上线前务必在自有域名检查一份合成报告的 201/200 及未授权 401，再用真机自愿上传。
- 官方文档：[D1 入门](https://developers.cloudflare.com/d1/get-started/)、[D1 绑定与预编译语句](https://developers.cloudflare.com/d1/worker-api/prepared-statements/)、[Workers Secrets](https://developers.cloudflare.com/workers/configuration/secrets/)、[Cron](https://developers.cloudflare.com/workers/configuration/cron-triggers/)、[R2 Workers API](https://developers.cloudflare.com/r2/api/workers/workers-api-reference/)。

### 发布工具和本地 workerd 验收
本目录新增 publisher/：先用原始签名成品做离线 dry run，严格核对 app ID、SDK、ABI、版本、
当前 cohort 的证书 pin、SHA256和大小。仅在所有者明确批准对象及桶公开状态后才可执行
原子条件 PutObject，不覆盖原对象、不枚举、不删除。已有 0.2 APK 可作为
bootstrap 私有归档（或用户另行接受既有公开访问），**不能作为 v2 的覆盖升级**。
无更高版本同一签名时，不能产生有效冷更。见 [publisher README](publisher/README.md)。

本目录新增 [runtime README](runtime/README.md)：使用 Cloudflare 官方 Miniflare/workerd
本地真实运行时，D1/R2 为本地模拟资源；16 组测试包括 D1 重启持久化、同 ID 并发和容量边界、
冷更开关、固定前缀、元数据/长度校验，以及删除对象后热配置继续且不再发布下载 URL。
没有使用线上账号、真实报告或真实 R2 测试资源。线上账户与配额仍需实际授权验证。
