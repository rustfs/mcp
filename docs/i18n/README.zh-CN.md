[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>面向 AI 助手的全能力 S3 对象存储管理与操作服务 —— 单一 Rust 二进制集成 394 个 MCP 工具</strong>
</p>

<p align="center">
  <a href="https://github.com/rustfs/mcp/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/rustfs/mcp/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="https://crates.io/crates/rustfs-mcp"><img alt="crates.io" src="https://img.shields.io/crates/v/rustfs-mcp.svg" /></a>
  <a href="https://docs.rs/rustfs-mcp"><img alt="docs.rs" src="https://docs.rs/rustfs-mcp/badge.svg" /></a>
  <a href="https://hub.docker.com/r/rustfs/mcp"><img alt="Docker Hub" src="https://img.shields.io/docker/v/rustfs/mcp?sort=semver&label=docker" /></a>
  <a href="https://github.com/rustfs/mcp/releases"><img alt="GitHub Release" src="https://img.shields.io/github/v/release/rustfs/mcp" /></a>
  <a href="../../LICENSE"><img alt="License" src="https://img.shields.io/crates/l/rustfs-mcp" /></a>
  <a href="https://crates.io/crates/rustfs-mcp"><img alt="Downloads" src="https://img.shields.io/crates/d/rustfs-mcp" /></a>
</p>

<p align="center">
  <a href="https://docs.rustfs.com/">📖 官方文档</a> ·
  <a href="../tools.md">🛠️ 394 个工具完整参考</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 问题反馈</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 社区讨论</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <strong>简体中文</strong> ·
  <a href="./README.fr.md">Français</a> ·
  <a href="./README.de.md">Deutsch</a> ·
  <a href="./README.ja.md">日本語</a> ·
  <a href="./README.ko.md">한국어</a> ·
  <a href="./README.pt.md">Português</a> ·
  <a href="./README.es.md">Español</a> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ 快速开始

### 方式一：使用 Docker 零编译接入（粘贴一段 JSON 即可）

直接使用官方已发布的多架构镜像（`rustfs/mcp:latest`，支持 `linux/amd64` 与 `linux/arm64`），无需安装 Rust 工具链，也无需本地编译。将以下内容粘贴到 MCP 客户端配置中（Claude Desktop、Cursor 等）：

```json
{
  "mcpServers": {
    "rustfs": {
      "command": "docker",
      "args": [
        "run", "--rm", "-i",
        "-e", "AWS_ENDPOINT_URL",
        "-e", "AWS_ACCESS_KEY_ID",
        "-e", "AWS_SECRET_ACCESS_KEY",
        "-e", "AWS_REGION",
        "rustfs/mcp:latest"
      ],
      "env": {
        "AWS_ENDPOINT_URL": "http://host.docker.internal:9000",
        "AWS_ACCESS_KEY_ID": "your_access_key",
        "AWS_SECRET_ACCESS_KEY": "your_secret_key",
        "AWS_REGION": "us-east-1"
      }
    }
  }
}
```

> **本地服务地址提示：** 在 macOS 和 Windows 上，容器可通过 `host.docker.internal:9000` 访问宿主机运行的 RustFS/MinIO；在 Linux 上，请在 `args` 中添加 `"--network", "host"` 并将端点改为 `http://localhost:9000`。若直连 AWS S3，删除 `AWS_ENDPOINT_URL` 即可。

> **端点要求：** 后端支持 HTTP 时，上面的地址仍可用于普通 S3 请求。从 v0.9.4 起，管理 API 端点和预签名 POST 目标必须使用 HTTPS，或在本机使用回环 IP 字面量。包含 [#158](https://github.com/rustfs/mcp/pull/158) 的构建将原先已适用于分片 SSE-C 的要求扩展到非分片 SSE-C 操作、STS `assume_role` 和预签名 GET/PUT URL。
>
> 原生安装或 Linux host 网络下，如果服务确实可从该地址访问，可用 `http://127.0.0.1:9000` 或 `http://[::1]:9000`。`localhost` 和 `host.docker.internal` 都是主机名，不是回环 IP 字面量。Docker Desktop 请用 `https://host.docker.internal:9000` 或其他可访问的 HTTPS 端点，并确保对应主机名的证书受信任。预签名 URL 的使用者也需要能访问目标地址。

### 方式二：通过 Cargo 安装（`crates.io`）

```bash
cargo install rustfs-mcp
```

随后将其添加到你的 MCP 客户端配置（Claude Desktop、Cursor 等）：

```json
{
  "mcpServers": {
    "rustfs": {
      "command": "rustfs-mcp",
      "env": {
        "AWS_ENDPOINT_URL": "http://localhost:9000",
        "AWS_ACCESS_KEY_ID": "your_access_key",
        "AWS_SECRET_ACCESS_KEY": "your_secret_key",
        "AWS_REGION": "us-east-1"
      }
    }
  }
}
```

配置完成后，直接对你的 AI 助手说：**“列出我所有的存储桶”**（或 `"list my buckets"`）。

---

## 🎯 为什么选择 RustFS MCP？

市面上大多数 S3 MCP Server 仅封装了最基础的 `list` / `get` / `put` / `delete` 接口。**RustFS MCP Server** 则面向真实的生产级存储运维与数据操作，通过单一内存安全的 Rust 二进制提供 **35 大能力域、共 394 个 S3 工具**，并针对 **RustFS**、**AWS S3** 与 **MinIO** 三端完成兼容测试与语义对齐。

| 维度 | 普通 S3 MCP Server | RustFS MCP Server |
| --- | --- | --- |
| **S3 能力覆盖** | 仅 5–10 个基础 CRUD 工具（列举、读写、删除） | **394 个生产工具**：公共访问阻止与策略公开状态（Public Access Block & Policy Status）、存储桶所有权控制（Ownership Controls）、传输加速（Transfer Acceleration）、Glacier 归档恢复与 S3 Select、生命周期管理、跨桶复制、对象锁定（WORM 合规保留与法律保留）、分段上传与服务端 `upload_part_copy`、版本控制、服务端加密（SSE-S3/KMS/DSSE）、存储桶策略与回读核验 ACL、CORS、事件通知、访问日志、静态网站、标签管理、请求者付费、预签名 URL、条件写与范围读、STS `assume_role` 临时凭证、RustFS 管理 API 工具（需 `--enable-admin`） |
| **AI Agent 安全护栏** | 几乎没有客户端安全提示 | 全量 **MCP 工具注解**（`readOnlyHint`、`destructiveHint`、`idempotentHint`）、服务端 `--read-only` 模式与 `--allowed-buckets` 白名单、STS `--session-token` 临时凭证支持、写入前本地规则校验、ACL 与复制删除回读确认、完整 SDK 错误因果链透传（`{:#}`） |
| **多后端兼容一致性** | 往往仅适配 AWS 或错误解析脆弱 | 面向 **RustFS**、**AWS S3** 与 **MinIO** 归一化处理后端差异（如 Object Lock / 公共访问阻止 / 所有权控制的未配置语义、RustFS 站点复制规则保留、未生效 ACL 识别、空 PUT 清除配置） |
| **部署与运行时** | 依赖 Python/Node 运行环境与庞大依赖树 | 单一原生 **Rust** 可执行文件 + 预编译发布压缩包（`cargo-binstall`）+ 官方多架构 Docker 镜像（`linux/amd64`、`linux/arm64`），支持可选 Linux `io_uring`，采用 **Apache-2.0** 协议 |

---

## 📦 安装方式

### 1. Docker 预构建镜像（推荐，免编译）

直接从 Docker Hub 拉取官方多架构镜像（支持 `linux/amd64` 和 `linux/arm64`）：

```bash
docker pull rustfs/mcp:latest
# 或固定具体发布版本：
docker pull rustfs/mcp:0.9.6
```

若需要让 AI 助手通过容器上传本地文件（`upload_file`、`upload_part`）或下载对象到本地（`get_object` 的 `download` 模式），请通过 `-v` 挂载宿主机目录：

```json
{
  "mcpServers": {
    "rustfs": {
      "command": "docker",
      "args": [
        "run", "--rm", "-i",
        "-v", "/path/to/local/files:/data",
        "-e", "AWS_ENDPOINT_URL",
        "-e", "AWS_ACCESS_KEY_ID",
        "-e", "AWS_SECRET_ACCESS_KEY",
        "-e", "AWS_REGION",
        "rustfs/mcp:latest"
      ],
      "env": {
        "AWS_ENDPOINT_URL": "http://host.docker.internal:9000",
        "AWS_ACCESS_KEY_ID": "your_access_key",
        "AWS_SECRET_ACCESS_KEY": "your_secret_key",
        "AWS_REGION": "us-east-1"
      }
    }
  }
}
```

### 2. 预编译二进制与 `cargo-binstall`

多平台预编译二进制压缩包与 `SHA256SUMS` 校验文件已发布在 [GitHub Releases](https://github.com/rustfs/mcp/releases)：

- **Linux**：`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`（静态链接）
- **macOS**：`aarch64-apple-darwin`（Apple Silicon）、`x86_64-apple-darwin`（Intel）
- **Windows**：`x86_64-pc-windows-msvc`

解压后将 `rustfs-mcp`（Windows 为 `rustfs-mcp.exe`）放入 `PATH`，或直接通过 [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall) 安装：

```bash
cargo binstall rustfs-mcp
```

### 3. 通过 Cargo 从 `crates.io` 安装

需要 Rust 1.85+（Rust 2024 Edition）。

```bash
# 标准安装（在 Linux、macOS 与 Windows 上开箱即用）：
cargo install rustfs-mcp

# 可选：启用 Linux io-uring 支持：
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. 从源码构建

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# 标准 Release 构建（全平台）
cargo build --release -p rustfs-mcp

# 可选：在 Linux 上启用 io-uring 支持
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# 生成的二进制路径：
./target/release/rustfs-mcp
```

### 5. 本地构建 Docker 镜像

`Dockerfile` 位于仓库根目录，直接运行即可：

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# 默认启用 Linux io-uring 构建
docker build -t rustfs/mcp .

# 如需禁用 io-uring 构建
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 MCP 客户端配置与使用说明

### 主流客户端配置文件路径

| 客户端 | 配置文件路径 / 命令 |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json`（全局）或 `.cursor/mcp.json`（项目级） |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json`（顶层键为 `"servers"` 且需指定 `"type": "stdio"`） |
| **Claude Code** | `claude mcp add` 命令行（示例见下） |

#### Claude Code（一行命令接入）

```bash
# 使用本地已安装的二进制
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# 或直接使用 Docker 镜像（免编译）
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://host.docker.internal:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- docker run --rm -i \
     -e AWS_ENDPOINT_URL -e AWS_ACCESS_KEY_ID -e AWS_SECRET_ACCESS_KEY -e AWS_REGION \
     rustfs/mcp:latest
```

#### VS Code（`.vscode/mcp.json`）

```json
{
  "servers": {
    "rustfs": {
      "type": "stdio",
      "command": "rustfs-mcp",
      "env": {
        "AWS_ENDPOINT_URL": "http://localhost:9000",
        "AWS_ACCESS_KEY_ID": "your_access_key",
        "AWS_SECRET_ACCESS_KEY": "your_secret_key",
        "AWS_REGION": "us-east-1"
      }
    }
  }
}
```

#### 通过命令行参数传递配置（`env` 的替代写法）

```json
{
  "mcpServers": {
    "rustfs": {
      "command": "rustfs-mcp",
      "args": [
        "--endpoint-url", "http://localhost:9000",
        "--access-key-id", "your_access_key",
        "--secret-access-key", "your_secret_key",
        "--region", "us-east-1",
        "--read-only",
        "--allowed-buckets", "prod-data,dr-assets",
        "--log-level", "info"
      ]
    }
  }
}
```

### 参数与环境变量说明

命令行参数优先级高于环境变量。执行 `rustfs-mcp --help` 可查看全部选项。

| 命令行参数 | 环境变量 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | 是 | — | S3 / AWS Access Key ID |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | 是 | — | S3 / AWS Secret Access Key |
| `--session-token` | `AWS_SESSION_TOKEN` | 否 | — | 可选的 AWS STS / IAM 临时会话令牌 |
| `--region` | `AWS_REGION` | 否 | `us-east-1` | S3 请求签名使用的区域 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | 否 | AWS S3 默认端点 | 自定义 S3 端点地址（RustFS、MinIO、LocalStack 等） |
| `--force-path-style` | — | 否 | `false`（自定义端点自动开启） | 强制使用 Path-Style 寻址 |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | 否 | `false` | 隐藏并阻断所有变更类工具（包括 `get_object` 的 `download` 模式）；仅提供读取、列举与 S3 Select 调用 |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | 否 | 全部存储桶 | 逗号分隔的存储桶白名单，作用于工具参数、复制目标与 `list_buckets` 输出。设置白名单后，`assume_role`、`admin_add_service_account` 和 `admin_add_user` 会从工具列表隐藏，直接调用也会被拒绝。 |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | 否 | `false` | 启用 RustFS 管理 API 工具（`admin_*`），通过 `--admin-endpoint-url` 指定的监听地址访问；需要管理员级凭证，默认隐藏 |
| `--log-level` | `RUST_LOG` | 否 | `rustfs_mcp=info` | 日志过滤级别（日志仅输出到 `stderr`，不干扰 MCP `stdout` 通信） |

### 推荐试用 Prompt 示例

- **日常巡检与安全审计：** “列出我所有的存储桶，检查 `prod-data` 的公共访问阻止配置、策略公开状态、版本控制和加密，并查看 `reports/2026/` 下最新的 20 个对象。”
- **原地查询数据（S3 Select）：** “使用 S3 Select 从 `app-logs` 的 `logs/2026-12-01.csv.gz` 中返回前 10 条错误行（`level = 'ERROR'`）。”
- **生命周期与归档恢复：** “查看 `analytics-raw` 当前的生命周期规则，新增一条规则：将 `tmp/` 前缀下的对象在 7 天后自动过期，并为 `archive/2024.parquet` 发起 7 天的 `Standard` 恢复请求。”
- **对象锁定（WORM 合规）：** “创建一个启用 Object Lock 的存储桶 `audit-archive`，设置默认 90 天 `GOVERNANCE` 保留策略，并查询 `2026/q4.parquet` 的保留期与法律保留状态。”
- **跨桶复制：** “读取 `prod-assets` 当前的复制规则，并配置规则将带有 `tier=critical` 标签的对象复制到 `dr-assets`。”
- **大文件与临时分享：** “列出 `media-uploads` 中所有进行中的分段上传，中止过期未完成的任务，并为 `releases/app.tar.gz` 生成一个有效期 1 小时的预签名下载链接。”

### 常见问题排查

- **报错 `compile_error!: feature io-uring requires cfg tokio_unstable`**：仅在显式启用 `--features io-uring`（或安装旧版 `v0.9.1`）时才会触发。使用 `--features io-uring` 构建时请附带 `RUSTFLAGS="--cfg tokio_unstable"`；标准安装直接省略该特性即可。
- **Docker 容器无法访问 `http://localhost:9000`**：容器内的 `localhost` 指向容器自身。macOS/Windows 请使用 `http://host.docker.internal:9000`；Linux 请在 `args` 中添加 `"--network", "host"`。
- **在 Docker 模式下使用本地文件路径**：调用 `upload_file`、`upload_part` 或 `get_object`（`mode: "download"`）时，需先用 `-v /本机目录:/data` 挂载目录，并在工具参数中使用 `/data/...` 路径。
- **查看调试日志**：设置 `RUST_LOG=debug` 或 `--log-level debug`。所有日志均定向输出至 `stderr`，不会破坏 MCP 的 `stdio` JSON-RPC 协议流。

---

## 🛠️ 支持的 S3 工具总览（共 394 个）

每个工具均带有 MCP 安全注解（`readOnlyHint`、`destructiveHint`、`idempotentHint`），帮助客户端自动决定是否弹出人工确认。全部 394 个工具的详细参数、风险提示及 RustFS / AWS S3 / MinIO 行为差异请参阅 **[`docs/tools.md`](../tools.md)**。

| 能力域 | 数量 | 包含工具 |
| --- | :---: | --- |
| **[存储桶管理与探测](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[对象读写、复制与检查](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[分段上传与服务端分片组装](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[版本控制](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[对象锁定（WORM 保留与法律保留）](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[生命周期管理](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[跨桶复制](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[复制扩展与事件监听（RustFS）](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[访问控制（策略、公共访问阻止与 ACL）](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[服务端加密](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[存储桶与对象标签](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[跨域资源共享（CORS）](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[事件通知](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[服务端访问日志](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[静态网站托管](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[请求者付费](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[传输加速](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[存储桶所有权控制](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[临时凭证（STS）](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 向量（向量存储桶、索引与查询）](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[管理 API（RustFS，需 --enable-admin）](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[管理 IAM（RustFS，需 --enable-admin）](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[管理桶配额与目标（RustFS，需 --enable-admin）](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[管理桶级运维（RustFS，需 --enable-admin）](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[管理运维：Heal、Rebalance 与 Pools（RustFS，需 --enable-admin）](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[管理远程分层与复制/通知/审计目标（RustFS，需 --enable-admin）](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[管理站点复制（RustFS，需 --enable-admin）](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[管理配置（RustFS，需 --enable-admin）](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[管理 KMS 密钥（RustFS，需 --enable-admin）](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[管理诊断、插件与批量任务（RustFS，需 --enable-admin）](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[扫描器与 ILM 运维](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[OIDC 与外部身份提供方管理](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[账号、权限与多因素认证管理](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[插件委托与对象 ZIP 下载](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Iceberg 与 S3 Tables 目录管理](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ 架构概览

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # 入口、CLI 解析与 stdio MCP 服务启动
│   ├── lib.rs                     # 库导出与公共 API
│   ├── config.rs                  # 配置管理、STS 令牌与安全护栏 CLI/环境变量选项
│   ├── admin_client.rs            # RustFS 管理 API 客户端（支持 HTTPS 传输，SigV4 签名）
│   ├── server/                    # MCP 协议层
│   │   ├── mod.rs                 # 工具注册（rmcp tool_router）与 394 个工具处理器
│   │   ├── guard.rs               # 运行时 --read-only 与 --allowed-buckets 强制执行
│   │   ├── requests.rs            # 工具请求结构与 JSON Schema 定义
│   │   ├── read_mode.rs           # get_object 读取模式处理
│   │   ├── download_mode.rs       # get_object 下载模式处理
│   │   ├── format_error.rs        # 带完整 SDK 错误链的格式化输出
│   │   ├── accelerate.rs          # 传输加速响应说明
│   │   ├── lifecycle.rs           # 生命周期规则可读摘要
│   │   ├── object_lock.rs         # Object Lock 读取说明
│   │   ├── ownership_controls.rs  # 存储桶所有权控制响应说明
│   │   ├── policy_status.rs       # 存储桶策略公开状态说明
│   │   ├── public_access_block.rs # 公共访问阻止摘要与说明
│   │   ├── replication.rs         # 复制规则可读摘要
│   │   ├── request_payment.rs     # 请求者付费后端差异说明
│   │   ├── restore.rs             # Glacier/归档恢复说明
│   │   ├── select_content.rs      # S3 Select 响应格式化
│   │   └── shell_quote.rs         # Shell 安全转义示例命令
│   └── s3_client/                 # S3 客户端层：按操作/领域模块化组织
│       ├── mod.rs                 # 客户端构建（含 STS 会话令牌）与操作重导出
│       ├── fake_s3.rs             # 仅测试用：进程内可编程 S3 模拟端点
│       ├── copy_source.rs         # copy_object 与 upload_part_copy 共用的 x-amz-copy-source 头构造
│       ├── sts.rs                 # STS AssumeRole 临时凭证
│       ├── accelerate/            # 存储桶传输加速配置
│       ├── acl/                   # 存储桶与对象 ACL（含回读验证）
│       ├── bucket_admin/          # head_bucket、区域、策略、策略状态与请求者付费
│       ├── cors/                  # 存储桶 CORS 配置
│       ├── encryption/            # 默认服务端加密
│       ├── lifecycle/             # 类型化生命周期规则与本地校验
│       ├── logging/               # 服务端访问日志
│       ├── multipart_uploads/     # 分段上传管理与 upload_part_copy
│       ├── notification/          # 事件通知配置
│       ├── object_lock/           # Object Lock 配置、保留期与法律保留
│       ├── ownership_controls/    # 存储桶所有权控制配置
│       ├── public_access_block/   # 存储桶公共访问阻止配置
│       ├── replication/           # 类型化复制规则与本地校验
│       ├── tagging/               # 存储桶与对象标签集
│       ├── versioning/            # 版本控制与对象版本操作
│       ├── website/               # 静态网站配置
│       └── …                      # 单操作模块（get_object、restore_object、select_object_content 等）
├── docs/
│   ├── tools.md                   # 全部 394 个工具的完整参数参考手册
│   └── i18n/                      # 多语言 README 与使用说明（8 种语言）
├── Dockerfile                     # 根目录多阶段 Dockerfile（支持可选 io-uring）
└── Cargo.toml                     # Crate 元数据、特性与 cargo-binstall 配置
```

---

## 📄 开源协议

本项目基于 [Apache License, Version 2.0](../../LICENSE) 开源 —— 完整协议文本请见 [LICENSE](../../LICENSE)。

Copyright 2024–2026 RustFS, Inc.

**RustFS** 是 RustFS, Inc. 的商标，其余商标归其各自所有者所有。
