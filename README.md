[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Full-surface S3 administration and object storage for AI assistants — 482 MCP tools in a single Rust binary</strong>
</p>

<p align="center">
  <a href="https://github.com/rustfs/mcp/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/rustfs/mcp/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="https://crates.io/crates/rustfs-mcp"><img alt="crates.io" src="https://img.shields.io/crates/v/rustfs-mcp.svg" /></a>
  <a href="https://docs.rs/rustfs-mcp"><img alt="docs.rs" src="https://docs.rs/rustfs-mcp/badge.svg" /></a>
  <a href="https://hub.docker.com/r/rustfs/mcp"><img alt="Docker Hub" src="https://img.shields.io/docker/v/rustfs/mcp?sort=semver&label=docker" /></a>
  <a href="https://github.com/rustfs/mcp/releases"><img alt="GitHub Release" src="https://img.shields.io/github/v/release/rustfs/mcp" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/crates/l/rustfs-mcp" /></a>
  <a href="https://crates.io/crates/rustfs-mcp"><img alt="Downloads" src="https://img.shields.io/crates/d/rustfs-mcp" /></a>
</p>

<p align="center">
  <a href="https://docs.rustfs.com/">📖 Documentation</a> ·
  <a href="./docs/tools.md">🛠️ 482-Tool Reference</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 Bug Reports</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 Discussions</a>
</p>

<p align="center">
  <strong>English</strong> ·
  <a href="./docs/i18n/README.zh-CN.md">简体中文</a> ·
  <a href="./docs/i18n/README.fr.md">Français</a> ·
  <a href="./docs/i18n/README.de.md">Deutsch</a> ·
  <a href="./docs/i18n/README.ja.md">日本語</a> ·
  <a href="./docs/i18n/README.ko.md">한국어</a> ·
  <a href="./docs/i18n/README.pt.md">Português</a> ·
  <a href="./docs/i18n/README.es.md">Español</a> ·
  <a href="./docs/i18n/README.ar.md">العربية</a>
</p>

---

## ⚡ Quick Start

### Option 1: Zero-Build with Docker (Paste One JSON Block)

Use the published multi-arch Docker image (`rustfs/mcp:latest`, supporting `linux/amd64` and `linux/arm64`) — no Rust toolchain or build step required. Paste this into your MCP client config (Claude Desktop, Cursor, etc.):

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

> **Local endpoint tip:** On macOS and Windows, `host.docker.internal:9000` reaches a RustFS/MinIO server running on your host. On Linux, pass `"--network", "host"` in `args` and use `http://localhost:9000`. Omit `AWS_ENDPOINT_URL` to connect directly to AWS S3.

> **Endpoint requirements:** The HTTP examples work for ordinary S3 requests where the backend supports them. Admin API endpoints and presigned POST destinations already require HTTPS or a literal loopback IP in v0.9.4 and later. Builds containing [#158](https://github.com/rustfs/mcp/pull/158) apply that requirement to non-multipart SSE-C operations as well as the already covered multipart SSE-C operations. They also require it for STS `assume_role`, and presigned GET/PUT URLs.
>
> For native installs or Linux host networking, use `http://127.0.0.1:9000` or `http://[::1]:9000` only if the service is reachable there. `localhost` and `host.docker.internal` are hostnames, not literal loopback IPs. On Docker Desktop, use `https://host.docker.internal:9000` or another reachable HTTPS endpoint with a certificate trusted for that hostname. Recipients of presigned URLs also need to be able to reach their destination.

### Option 2: Install via Cargo (`crates.io`)

```bash
cargo install rustfs-mcp
```

Then add it to your MCP client config (Claude Desktop, Cursor, etc.):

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

Then ask your assistant: **"list my buckets"**.

---

## 🎯 Why RustFS MCP?

Most S3 MCP servers stop at basic `list` / `get` / `put` / `delete` wrappers. **RustFS MCP Server** gives AI agents real production S3 administration and data operations — **482 tools across 35 domains** — in a single memory-safe Rust binary tested against **RustFS**, **AWS S3**, and **MinIO**.

| Capability | Typical S3 MCP Servers | RustFS MCP Server |
| --- | --- | --- |
| **S3 Operation Surface** | 5–10 basic CRUD tools (`list`, `get`, `put`, `delete`) | **482 tools**: Public Access Block & Policy Status, Bucket Ownership Controls, Transfer Acceleration, Glacier Restore & S3 Select, Lifecycle, Replication, Object Lock (WORM & Legal Hold), Multipart Upload & Server-Side `upload_part_copy`, Versioning, Encryption (SSE-S3/KMS/DSSE), Bucket Policies & Verified ACLs, CORS, Event Notifications, Access Logging, Static Websites, Tagging, Request Payment, Presigned URLs & POST Policies, Conditional Writes & Range Reads, STS `assume_role` Temporary Credentials, RustFS Admin API Tools (behind `--enable-admin`), Admin KMS Key Management (behind `--enable-admin`) |
| **AI Safety & Guardrails** | Minimal or no client hints | Full **MCP tool annotations** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), server-side `--read-only` mode, `--allowed-buckets` allowlist, and `--denied-tools` blocklist, temporary STS `--session-token` support, local validation before mutation, read-back verification for ACLs and replication deletes, and full SDK error cause chains (`{:#}`) |
| **Multi-Backend Parity** | Often AWS-only or brittle error parsing | Normalized across **RustFS**, **AWS S3**, and **MinIO** — cleanly handles backend-specific semantics (Object Lock / Public Access Block / Ownership Controls unset states, RustFS site replication survival, non-enforcing ACL detection, empty-PUT clearing) |
| **Deployment & Runtime** | Python/Node runtime + dependency tree | Single native **Rust** binary + prebuilt release archives (`cargo-binstall`) + published multi-arch Docker image (`linux/amd64`, `linux/arm64`), optional Linux `io_uring`, **Apache-2.0** licensed |

---

## 📦 Installation

### 1. Docker (Prebuilt Image — Recommended)

Pull the official multi-architecture image from Docker Hub (`linux/amd64` and `linux/arm64`):

```bash
docker pull rustfs/mcp:latest
# Or pin a specific release tag:
docker pull rustfs/mcp:0.9.6
```

If you want your assistant to upload local files (`upload_file`, `upload_part`) or save downloads (`get_object` in `download` mode) from inside the container, bind-mount a host directory:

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

### 2. Prebuilt Release Binaries & `cargo-binstall`

Precompiled archives and `SHA256SUMS` are published on [GitHub Releases](https://github.com/rustfs/mcp/releases) for:

- **Linux**: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (static binaries)
- **macOS**: `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Windows**: `x86_64-pc-windows-msvc`

Extract the archive and place `rustfs-mcp` (or `rustfs-mcp.exe`) on your `PATH`, or install via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo (`crates.io`)

Requires Rust 1.85+ (Rust edition 2024).

```bash
# Standard install (works out of the box on Linux, macOS, and Windows):
cargo install rustfs-mcp

# Optional: enable Linux io-uring support:
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. Build from Source

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Standard release build (all platforms)
cargo build --release -p rustfs-mcp

# Optional: enable Linux io-uring support
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# Binary output:
./target/release/rustfs-mcp
```

### 5. Build Docker Image Locally

The `Dockerfile` sits at the repository root:

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Build with Linux io-uring enabled (default)
docker build -t rustfs/mcp .

# Or build without io-uring
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 MCP Client Configuration & Usage Guide

### Client Config Locations

| Client | Configuration File / Command |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (global) or `.cursor/mcp.json` (project) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (uses top-level `"servers"` with `"type": "stdio"`) |
| **Claude Code** | `claude mcp add` CLI (example below) |

#### Claude Code (CLI One-Liner)

```bash
# Using the installed binary
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# Or using the Docker image (zero-build)
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://host.docker.internal:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- docker run --rm -i \
     -e AWS_ENDPOINT_URL -e AWS_ACCESS_KEY_ID -e AWS_SECRET_ACCESS_KEY -e AWS_REGION \
     rustfs/mcp:latest
```

#### VS Code (`.vscode/mcp.json`)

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

#### Passing Options as CLI Arguments (Alternative to `env`)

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

### Configuration Options

Command-line arguments take precedence over environment variables. Run `rustfs-mcp --help` to inspect all options.

| CLI Option | Environment Variable | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | Yes | — | S3 / AWS Access Key ID |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | Yes | — | S3 / AWS Secret Access Key |
| `--session-token` | `AWS_SESSION_TOKEN` | No | — | Optional AWS STS / IAM temporary session token |
| `--region` | `AWS_REGION` | No | `us-east-1` | Region used for S3 request signing |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | No | AWS S3 default | Custom S3 endpoint URL (RustFS, MinIO, LocalStack, etc.) |
| `--force-path-style` | — | No | `false` (auto-enabled for custom endpoints) | Force path-style S3 addressing |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | No | `false` | Hide and block all mutating tools (including `get_object` `download` mode and archive exports); only read/list/S3 Select calls are served |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | No | All buckets | Comma-separated bucket allowlist enforced across tool arguments, replication destinations, S3 locations in Iceberg creates, registrations, and commits, and `list_buckets` output. A configured allowlist hides and blocks credential-management tools (STS and IAM credential/archive/password/MFA/policy writes), whole-site replication and cluster-wide admin mutations (config, KMS, pools, rebalance, tier changes including `admin_add_tier`, targets, switches, plugins, OIDC/IDP, delegations, batch jobs, speedtest, force-unlock, TLS publish, quota migration), cross-bucket metadata reads (`admin_cluster_usage`, `admin_top_locks`, `admin_site_replication_status`/`metainfo`, `admin_list_remote_targets`, `admin_list_notification_subscriptions`, `admin_tier_deletion_check`, `admin_get_kms_key`, `admin_kms_rekey_status`, `admin_evaluate_account_permissions`, pool status/listings, MRF responsibility listings, ILM transition/recovery reads, plugin delegation reads), `admin_download_object_zip`, `admin_import_bucket_metadata`, and `admin_validate_oidc_config`. Bucket-optional tools (`admin_export_bucket_metadata`, `admin_get_gateway_key_inventory`, `admin_flush_object_data_cache`, `admin_heal`) require an explicit allowed `bucket_name`. |
| `--denied-tools` | `RUSTFS_MCP_DENIED_TOOLS` | No | — | Comma-separated tool names to hide from the tool list and refuse on call (e.g. `admin_add_user,presigned_url`), useful for turning individual tools off in read-write mode. Entries are trimmed and deduplicated and keep their case (tool names are snake_case); names that match no registered tool are ignored, and the list applies on top of `--read-only` (either one that hits hides and refuses a tool). |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | With `--enable-admin` | — | RustFS Admin V5 listener. Use HTTPS or a loopback IP. S3 operations stay on `--endpoint-url`. |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | No | `false` | Serve the RustFS admin API tools (`admin_*`) over the dedicated management listener; they need admin-grade credentials and are hidden by default |
| `--transport` | `RUSTFS_MCP_TRANSPORT` | No | `stdio` | MCP transport to serve: `stdio` or `http` (stateless Streamable HTTP on `/mcp` with `GET /healthz`) |
| `--http-addr` | `RUSTFS_MCP_HTTP_ADDR` | No | `127.0.0.1:8080` | Socket address to bind when `--transport http` is selected |
| `--log-level` | `RUST_LOG` | No | `rustfs_mcp=info` | Tracing filter (logs write to `stderr` so `stdout` stays clean for MCP stdio) |

#### Streamable HTTP Transport

To run as a stateless Streamable HTTP MCP server instead of `stdio`:

```bash
rustfs-mcp \
  --transport http \
  --http-addr 127.0.0.1:8080 \
  --endpoint-url http://localhost:9000 \
  --access-key-id your_access_key \
  --secret-access-key your_secret_key
```

- **MCP endpoint:** `POST /mcp` (stateless Streamable HTTP; returns JSON responses directly and falls back to SSE when notifications are emitted).
- **Health check:** `GET /healthz` returns `200 OK` with body `ok\n`.
- **Host/Origin validation & shutdown:** Binds to loopback (`127.0.0.1:8080`) and enforces loopback `Host` (`localhost`, `127.0.0.1`, `::1`) and `Origin` validation (`http://` and `https://` loopback origins on any port) by default for DNS-rebinding and cross-origin protection; handles `SIGINT`/`SIGTERM` gracefully.

> **Security warning:** HTTP mode provides **no built-in client authentication or TLS**, and `Host`/`Origin` validation is not authentication. Keep it bound to loopback for local use, or place it behind a trusted network boundary or authenticated TLS-terminating reverse proxy before binding to a non-loopback address.

### Example Prompts to Try

- **Explore & audit security:** *"List my buckets, check Public Access Block, policy public status, versioning, and encryption on `prod-data`, and show the 20 latest objects under `reports/2026/`."*
- **Query data in place (S3 Select):** *"Use S3 Select to return the first 10 error rows (`level = 'ERROR'`) from `logs/2026-12-01.csv.gz` in `app-logs`."*
- **Lifecycle & archive restore:** *"Inspect lifecycle rules on `analytics-raw`, add a rule expiring objects under `tmp/` after 7 days, and request a 7-day `Standard` restore for `archive/2024.parquet`."*
- **Object Lock (WORM compliance):** *"Create a lock-enabled bucket named `audit-archive`, set a 90-day `GOVERNANCE` default retention, and inspect the retention and legal hold status of `2026/q4.parquet`."*
- **Cross-bucket replication:** *"Read the current replication configuration on `prod-assets` and set up a rule replicating objects tagged `tier=critical` to `dr-assets`."*
- **Large files & sharing:** *"List in-progress multipart uploads in `media-uploads`, abort any stale ones, and generate a 1-hour presigned download URL for `releases/app.tar.gz`."*

### Troubleshooting

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: Only triggered when opting into `--features io-uring` (or installing legacy `v0.9.1`). Pass `RUSTFLAGS="--cfg tokio_unstable"` when building with `--features io-uring`, or omit the feature for a standard build.
- **Docker cannot reach `http://localhost:9000`**: Inside a container, `localhost` points to the container itself. Use `http://host.docker.internal:9000` on macOS/Windows, or add `"--network", "host"` in `args` on Linux.
- **File paths with Docker**: When calling `upload_file`, `upload_part`, or `get_object` (`mode: "download"`), mount your local folder into the container (e.g. `-v /Users/you/files:/data`) and reference paths under `/data/...`.
- **Debug logs**: Set `RUST_LOG=debug` or `--log-level debug`. All logs are emitted to `stderr` and never corrupt the MCP `stdio` JSON-RPC stream.

---

## 🛠️ Supported S3 & Admin Tools (482 Tools)

Every tool includes MCP tool annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) so MCP clients can automatically decide when to prompt for confirmation. See **[`docs/tools.md`](./docs/tools.md)** for complete parameters, warnings, and RustFS / AWS S3 / MinIO behavior notes for all 482 tools.

| Domain | Count | Tools |
| --- | :---: | --- |
| **[Bucket Management & Inspection](./docs/tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Object Operations & Inspection](./docs/tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[Multipart Uploads & Server-Side Assembly](./docs/tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Versioning](./docs/tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM & Legal Hold)](./docs/tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Bucket Lifecycle](./docs/tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Cross-Bucket Replication](./docs/tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Replication Extensions & Event Listening (RustFS)](./docs/tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[Access Control (Policies, Public Access Block & ACLs)](./docs/tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Server-Side Encryption](./docs/tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Bucket & Object Tagging](./docs/tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](./docs/tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Event Notifications](./docs/tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Server Access Logging](./docs/tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Static Website Hosting](./docs/tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Request Payment](./docs/tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[Transfer Acceleration](./docs/tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[Bucket Ownership Controls](./docs/tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[Temporary Credentials (STS)](./docs/tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 Vectors (Vector Buckets, Indexes & Queries)](./docs/tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[Admin (RustFS, behind --enable-admin)](./docs/tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[Admin IAM (RustFS, behind --enable-admin)](./docs/tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[Admin Bucket Management (RustFS, behind --enable-admin)](./docs/tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[Admin Bucket Operations (RustFS, behind --enable-admin)](./docs/tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[Admin Ops — Heal, Rebalance & Pools (RustFS, behind --enable-admin)](./docs/tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[Admin Remote Tiers & Targets (RustFS, behind --enable-admin)](./docs/tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[Admin Site Replication (RustFS, behind --enable-admin)](./docs/tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[Admin Config (RustFS, behind --enable-admin)](./docs/tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[Admin KMS (RustFS, behind --enable-admin)](./docs/tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[Admin Diagnostics, Plugins & Batch Jobs (RustFS, behind --enable-admin)](./docs/tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[Admin Scanner & ILM Operations (RustFS, behind --enable-admin)](./docs/tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[Admin OIDC & External IDP (RustFS, behind --enable-admin)](./docs/tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[Admin Account, Permissions & MFA (RustFS, behind --enable-admin)](./docs/tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[Admin Plugin Delegations & Object ZIP Downloads (RustFS, behind --enable-admin)](./docs/tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Admin Iceberg / S3 Tables REST Catalog (RustFS, behind --enable-admin)](./docs/tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ Architecture

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # Entry point, CLI parsing, and stdio MCP server startup
│   ├── lib.rs                     # Library exports and public API
│   ├── config.rs                  # Configuration management, STS token, and guardrail CLI/env options
│   ├── admin_client.rs             # RustFS admin API client (HTTPS-capable transport, SigV4-signed)
│   ├── server/                    # MCP protocol layer
│   │   ├── mod.rs                 # Tool registration (rmcp tool_router) and 482 tool handlers
│   │   ├── guard.rs               # Runtime --read-only, --allowed-buckets, and --denied-tools enforcement
│   │   ├── requests/              # Domain-split tool request payload types (JSON schemas)
│   │   ├── read_mode.rs           # get_object read-mode handling
│   │   ├── download_mode.rs       # get_object download-mode handling
│   │   ├── format_error.rs        # Error formatting with full SDK cause chains
│   │   ├── accelerate.rs          # Transfer acceleration response notes
│   │   ├── lifecycle.rs           # Readable lifecycle-rule summaries
│   │   ├── object_lock.rs         # Object Lock read notes
│   │   ├── ownership_controls.rs  # Bucket ownership controls response notes
│   │   ├── policy_status.rs       # Bucket policy public-status notes
│   │   ├── public_access_block.rs # Public Access Block summaries and notes
│   │   ├── replication.rs         # Readable replication-rule summaries
│   │   ├── request_payment.rs     # Request payment backend notes
│   │   ├── restore.rs             # Glacier/archive restore notes
│   │   ├── select_content.rs      # S3 Select response formatting
│   │   └── shell_quote.rs         # Shell-quoted example commands
│   └── s3_client/                 # S3 layer: one module per S3 operation/domain
│       ├── mod.rs                 # Client construction (including STS session tokens) and re-exports
│       ├── fake_s3.rs             # Tests only: in-process S3 endpoint with scripted answers
│       ├── copy_source.rs         # Shared x-amz-copy-source header builder (copy & part copy)
│       ├── sts.rs                 # STS AssumeRole and AssumeRoleWithWebIdentity temporary credentials
│       ├── accelerate/            # Bucket Transfer Acceleration configuration
│       ├── acl/                   # Bucket and object ACLs (with read-back verification)
│       ├── bucket_admin/          # head_bucket, location, policies, policy status, request payment
│       ├── cors/                  # Bucket CORS configuration
│       ├── encryption/            # Default server-side encryption
│       ├── lifecycle/             # Typed lifecycle rules and local validation
│       ├── logging/               # Server access logging
│       ├── multipart_uploads/     # Multipart management and upload_part_copy
│       ├── notification/          # Event notification configurations
│       ├── object_lock/           # Object Lock configuration, retention, legal hold
│       ├── ownership_controls/    # Bucket Ownership Controls configuration
│       ├── public_access_block/   # Bucket Public Access Block configuration
│       ├── replication/           # Typed replication rules and local validation
│       ├── tagging/               # Bucket and object tag sets
│       ├── versioning/            # Versioning state and object versions
│       ├── website/               # Static website configuration
│       └── …                      # Per-operation files (get_object, restore_object, select_object_content, …)
├── docs/
│   ├── tools.md                   # Complete parameter reference for all 482 tools
│   └── i18n/                      # Localized README & usage guides (8 languages)
├── Dockerfile                     # Multi-stage root Dockerfile (with optional io-uring)
└── Cargo.toml                     # Crate metadata, features, and cargo-binstall config
```

---

## 📄 License

Licensed under the [Apache License, Version 2.0](./LICENSE) — see the [LICENSE](./LICENSE) file for the full text.

Copyright 2024–2026 RustFS, Inc.

**RustFS** is a trademark of RustFS, Inc. All other trademarks are the property of their respective owners.
