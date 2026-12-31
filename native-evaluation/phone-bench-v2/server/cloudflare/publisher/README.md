# APK 发布前检查 / 单对象创建

面向 Linux/Dot 云端运维机，不是 Android 端代码。默认只检查本地文件，不读取 R2 配置、不建立网络连接，也不更新 Worker、D1 或手机清单。需要官方 Android Build Tools 的 `aapt2` 和 `apksigner` 在 PATH 中；不要使用来自 APK 的工具。

```sh
python3 publish_apk.py ./candidate.apk --bucket YOUR_BUCKET --current-version 2
```

普通模式：把 `--current-version` 设为这批设备**已发布的最高 versionCode**，不低于 2（工具不查询已发布版本）。只有同包名、固定单签名证书、包含 v2/v3 签名、ARM64-only、minSdk 26、targetSdk ≥35、非拆分包、版本严格增加及不超过 32 MiB 的 APK 通过。工具检查私有快照；显示的 SHA-256 是实际成品文件的值，不能替代签名。如果没有原签名私钥，就**不能**提供原地冷升级，勿换签冒充更新。归档旧版时可加 `--bootstrap`，仅接受仓库已审计的 v2 原文件和证书，不会生成升级配置。不能用归档模式发布另一个 v2，或声称这是 v2→v3 更新。

## 单对象写入（需要单独、明确的所有者批准）

1. 先做 dry run，将输出的完整 `bucket_object` 与准备授权的对象逐字核对。唯一可写路径是 `opencore-bench/releases/v<版本号>/<APK-SHA256>.apk`。应用路径保护不是 R2 权限隔离；优先使用专用、无公共访问的桶以及仅限该桶的 Object Read & Write 凭据。
2. **先确认桶本身的公开状态。** 存在 r2.dev、域名/CDN 或其他已有 Worker 路由时，写入本身就可能公开 APK。工具不检查、不修改这些设置。只有已独立确认私有且所有者同意私有写入时，才选 `private-confirmed`；若无法确认，必须先取得所有者对**可能已能公开下载**的明确同意，才可选 `public-accepted`。仅同意保存凭据、仅同意私有存放，均不等于同意公开。
3. `requirements-publish.txt` 锁定了本方案离线 Stubber 验证过的 boto3/botocore。将依赖装在专用 venv；安装依赖是独立联网步骤。写入模式只使用显式指定、当前用户拥有的非符号链接普通文件（建议 0600），包含无引号的一行一个 `R2_ENDPOINT`、`R2_REGION`（auto）、`R2_BUCKET`、`R2_ACCESS_KEY_ID`、`R2_SECRET_ACCESS_KEY`。不要把值传到命令行、仓库或 CI 日志。不要在代码库内保管凭据。
4. 在**同一个 dry-run 命令**后附加 `--publish --confirm-object 'EXACT_BUCKET_AND_KEY' --credentials-file /path/to/private/r2.env --access-confirmation private-confirmed`。路径是占位符，不是凭据值。根据实际确认选择上一步中的模式，勿代替用户选择。
5. 只发出一个带 `If-None-Match: *` 的 PutObject，不列桶、不删除、不设置公共 ACL、不覆盖和不做无条件重试；遇 412 只可复核同名对象。校验 HEAD 的长度、类型、元数据 `sha256` 和 `version`，再用 ETag 条件 GET，完整读取并复算字节数与 SHA-256。无条件写入、校验失败、限流、传输结果不确定、409 状态，都不能当作成功。若返回不确定，先人工核查；未启用路由、也不会擅自删除可能已写入的对象。
6. 只有 **正常更高版**完成字节回验才输出停用状态的 `APK_ENABLED=false`、`APK_VERSION`、`APK_SHA256`、`APK_SIZE`。本工具**不会**部署 Worker 或启用下载清单。公开 Worker 下载入口是单独的操作和授权；签发后的证书/版本、手机端安装器确认仍然有效。工具不能防止其他拥有桶权限的主体之后删除或重写对象。

官方语义：[Cloudflare R2 条件写入](https://developers.cloudflare.com/r2/api/s3/conditional-operations/)、[S3 兼容性及原子性](https://developers.cloudflare.com/r2/api/s3/api/)。同一批次更高版本号仍需发布流程串行管理；按哈希命名并不锁定同一版本下的其他哈希。

本地测试：在本目录运行 `python3 -m unittest -v`。stdlib 测试使用合成字节/伪造的 Android 工具输出，**不代表真签名 APK 或真实 R2 服务测试**；安装锁定依赖后还会运行实际 boto3 客户端 + botocore Stubber 的请求契约测试，不访问 Cloudflare。要用真实成品检查，可运行最上面的只读 dry run。
