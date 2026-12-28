[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>AI アシスタント向けの本格的な S3 オブジェクトストレージ管理・操作サーバー — 単一 Rust バイナリに 394 の MCP ツールを搭載</strong>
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
  <a href="https://docs.rustfs.com/">📖 ドキュメント</a> ·
  <a href="../tools.md">🛠️ 全 394 ツール詳細リファレンス</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 バグ報告</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 ディスカッション</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="./README.fr.md">Français</a> ·
  <a href="./README.de.md">Deutsch</a> ·
  <strong>日本語</strong> ·
  <a href="./README.ko.md">한국어</a> ·
  <a href="./README.pt.md">Português</a> ·
  <a href="./README.es.md">Español</a> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ クイックスタート

### 方法 1：Docker でビルド不要の即時セットアップ（JSON を 1 ブロック貼るだけ）

公開済みのマルチアーキテクチャ公式イメージ（`rustfs/mcp:latest`、`linux/amd64` / `linux/arm64` 対応）を使えば、Rust ツールチェーンもビルドも不要です。MCP クライアント（Claude Desktop、Cursor など）の設定に以下を貼り付けてください：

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

> **ローカル接続のヒント：** macOS / Windows では `host.docker.internal:9000` でホスト上の RustFS / MinIO に接続できます。Linux では `args` に `"--network", "host"` を追加し、`http://localhost:9000` を指定してください。AWS S3 に直接接続する場合は `AWS_ENDPOINT_URL` を省略します。

> **エンドポイントの要件：** HTTP の例は通常の S3 リクエスト用です。管理 API、SSE-C、STS、署名付き URL を使用する前に、[HTTPS とループバック IP の要件](../../README.md)を確認してください。

### 方法 2：Cargo（`crates.io`）でインストール

```bash
cargo install rustfs-mcp
```

インストール後、MCP クライアント（Claude Desktop、Cursor など）の設定に以下を追加します：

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

設定できたら、アシスタントに **「バケット一覧を表示して」**（または `"list my buckets"`）と話しかけてみてください。

---

## 🎯 なぜ RustFS MCP を選ぶのか？

多くの S3 MCP サーバーは基本的な `list` / `get` / `put` / `delete` のみに留まっています。**RustFS MCP Server** は、本番運用レベルの S3 管理とデータ操作を AI エージェントに提供するために設計されており、**35 分野・全 394 ツール** をメモリ安全な単一 Rust バイナリに集約し、**RustFS**・**AWS S3**・**MinIO** の 3 バックエンドで動作検証済みです。

| 比較項目 | 一般的な S3 MCP サーバー | RustFS MCP Server |
| --- | --- | --- |
| **S3 対応範囲** | 5〜10 個の基本 CRUD ツール（`list`, `get`, `put`, `delete`） | **394 ツール**：パブリックアクセスブロック＆ポリシーステータス、バケット所有権コントロール、転送アクセラレーション、Glacier 復元＆S3 Select、ライフサイクル、バケット間レプリケーション、Object Lock（WORM 保持・リーガルホールド）、マルチパートアップロード＆サーバー側 `upload_part_copy`、バージョニング、暗号化（SSE-S3/KMS/DSSE）、バケットポリシー＆リードバック検証付き ACL、CORS、イベント通知、アクセスログ、静的ウェブサイト、タグ管理、リクエスト元払い、署名付き URL、条件付き書き込み＆範囲読み取り、STS `assume_role` 一時認証情報、RustFS 管理 API ツール（`--enable-admin` 必須） |
| **AI エージェント向け安全設計** | クライアントへの安全性ヒントが乏しい | 全ツールに **MCP アノテーション**（`readOnlyHint`, `destructiveHint`, `idempotentHint`）を付与、サーバー側 `--read-only` モードと `--allowed-buckets` 許可リスト、一時的な STS `--session-token` サポート、変更前のローカル検証、ACL・レプリケーション削除後のリードバック確認、完全な SDK エラー原因チェーン（`{:#}`）を返却 |
| **マルチバックエンド互換** | AWS 専用またはエラー解析が不安定 | **RustFS**・**AWS S3**・**MinIO** 間の仕様差を吸収（Object Lock／パブリックアクセスブロック／所有権コントロール未設定時の統一挙動、RustFS サイトレプリケーションの残存検出、ACL 非適用サーバーの検知、空 PUT による設定クリア） |
| **配布とランタイム** | Python/Node 実行環境と依存パッケージ群 | 単一ネイティブ **Rust** バイナリ＋ビルド済みリリースアーカイブ（`cargo-binstall`）＋公開済みマルチアーキテクチャ Docker イメージ（`linux/amd64`, `linux/arm64`）、オプションの Linux `io_uring`、**Apache-2.0** ライセンス |

---

## 📦 インストール方法

### 1. Docker（ビルド済み公式イメージ — 推奨）

Docker Hub からマルチアーキテクチャ公式イメージ（`linux/amd64`・`linux/arm64`）を取得します：

```bash
docker pull rustfs/mcp:latest
# バージョンを固定する場合：
docker pull rustfs/mcp:0.9.6
```

コンテナ内からローカルファイルをアップロード（`upload_file`, `upload_part`）したり、ローカルにダウンロード保存（`get_object` の `download` モード）したい場合は、ホストディレクトリをマウントしてください：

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

### 2. ビルド済みバイナリ ＆ `cargo-binstall`

各プラットフォーム向けビルド済みアーカイブと `SHA256SUMS` は [GitHub Releases](https://github.com/rustfs/mcp/releases) で公開されています：

- **Linux**：`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`（静的リンク）
- **macOS**：`aarch64-apple-darwin`（Apple Silicon）、`x86_64-apple-darwin`（Intel）
- **Windows**：`x86_64-pc-windows-msvc`

展開した `rustfs-mcp`（または `rustfs-mcp.exe`）を `PATH` に配置するか、[`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall) でインストールできます：

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo（`crates.io`）

Rust 1.85 以上（Rust Edition 2024）が必要です。

```bash
# 標準インストール（Linux / macOS / Windows すべてで追加設定なしで動作）：
cargo install rustfs-mcp

# オプション：Linux io-uring サポートを有効化：
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. ソースからビルド

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# 標準リリースビルド（全プラットフォーム対応）
cargo build --release -p rustfs-mcp

# オプション：Linux io-uring サポートを有効化
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# 出力バイナリ：
./target/release/rustfs-mcp
```

### 5. Docker イメージをローカルでビルド

`Dockerfile` はリポジトリのルート直下に配置されています：

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Linux io-uring 有効でビルド（デフォルト）
docker build -t rustfs/mcp .

# io-uring 無効でビルドする場合
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 MCP クライアント設定と使い方ガイド

### 主要クライアントの設定ファイル場所

| クライアント | 設定ファイル / コマンド |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json`（グローバル）または `.cursor/mcp.json`（プロジェクト） |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json`（トップレベル `"servers"` と `"type": "stdio"` を使用） |
| **Claude Code** | `claude mcp add` コマンド（下記参照） |

#### Claude Code（ワンライナー登録）

```bash
# インストール済みバイナリを使用
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# Docker イメージを使用（ビルド不要）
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

#### CLI 引数で設定を渡す方法（`env` の代替）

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

### 設定オプション一覧

コマンドライン引数は環境変数より優先されます。全オプションは `rustfs-mcp --help` で確認できます。

| CLI オプション | 環境変数 | 必須 | デフォルト | 説明 |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | はい | — | S3 / AWS アクセスキー ID |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | はい | — | S3 / AWS シークレットアクセスキー |
| `--session-token` | `AWS_SESSION_TOKEN` | いいえ | — | 任意の AWS STS / IAM 一時セッショントークン |
| `--region` | `AWS_REGION` | いいえ | `us-east-1` | S3 リクエスト署名に使用するリージョン |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | いいえ | AWS S3 標準 | カスタム S3 エンドポイント URL（RustFS、MinIO、LocalStack など） |
| `--force-path-style` | — | いいえ | `false`（カスタムエンドポイント時は自動有効） | パススタイル S3 アドレッシングを強制 |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | いいえ | `false` | 変更系ツールをすべて隠蔽・ブロック（`get_object` の `download` モードを含む）。読み取り・一覧・S3 Select のみを提供 |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | いいえ | すべてのバケット | ツール引数・レプリケーション先・`list_buckets` 出力に適用されるカンマ区切りのバケット許可リスト。許可リストを設定すると、`assume_role`、`admin_add_service_account`、`admin_add_user` は非表示になり、呼び出しも拒否されます。 |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | いいえ | `false` | RustFS 管理 API ツール（`admin_*`）を `--admin-endpoint-url` で指定したエンドポイントで提供。管理者レベルの資格情報が必要で、既定では非表示 |
| `--log-level` | `RUST_LOG` | いいえ | `rustfs_mcp=info` | ログレベル（MCP `stdout` を汚さないよう `stderr` に出力） |

### プロンプト活用例

- **調査とセキュリティ監査：** *「バケット一覧を表示し、`prod-data` のパブリックアクセスブロック、ポリシーの公開ステータス、バージョニング、暗号化を確認したうえで、`reports/2026/` 配下の最新 20 オブジェクトを教えて。」*
- **その場でデータ照会（S3 Select）：** *「S3 Select で `app-logs` の `logs/2026-12-01.csv.gz` から先頭 10 件のエラー行（`level = 'ERROR'`）を返して。」*
- **ライフサイクルとアーカイブ復元：** *「`analytics-raw` のライフサイクルルールを確認し、`tmp/` 配下を 7 日後に期限切れにするルールを追加して、`archive/2024.parquet` に 7 日間の `Standard` 復元をリクエストして。」*
- **Object Lock（WORM コンプライアンス）：** *「Object Lock 有効のバケット `audit-archive` を作成し、デフォルト 90 日間の `GOVERNANCE` 保持を設定して、`2026/q4.parquet` の保持期限とリーガルホールド状態を確認して。」*
- **バケット間レプリケーション：** *「`prod-assets` の現在のレプリケーション設定を確認し、`tier=critical` タグが付いたオブジェクトを `dr-assets` に複製するルールを設定して。」*
- **大容量ファイルと共有：** *「`media-uploads` で進行中のマルチパートアップロードを一覧表示し、古い未完了アップロードを中止して、`releases/app.tar.gz` の 1 時間有効な署名付きダウンロード URL を発行して。」*

### トラブルシューティング

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**：`--features io-uring` を明示的に指定した（または旧バージョン `v0.9.1` をインストールした）場合にのみ発生します。`--features io-uring` でビルドする際は `RUSTFLAGS="--cfg tokio_unstable"` を指定し、標準ビルドではこの機能を省略してください。
- **Docker から `http://localhost:9000` に接続できない**：コンテナ内の `localhost` はコンテナ自身を指します。macOS/Windows では `http://host.docker.internal:9000` を指定し、Linux では `args` に `"--network", "host"` を追加してください。
- **Docker 利用時のローカルファイルパス**：`upload_file`、`upload_part`、`get_object`（`mode: "download"`）を使う場合は、`-v /host/dir:/data` でディレクトリをマウントし、`/data/...` を指定してください。
- **デバッグログの確認**：`RUST_LOG=debug` または `--log-level debug` を設定してください。ログはすべて `stderr` に出力されるため MCP の `stdio` JSON-RPC 通信を妨げません。

---

## 🛠️ 対応 S3 ツール一覧（全 394 ツール）

すべてのツールに MCP アノテーション（`readOnlyHint`, `destructiveHint`, `idempotentHint`）が付与されており、クライアントが確認ダイアログ要否を自動判定できます。全 394 ツールの詳細なパラメータ・警告・RustFS / AWS S3 / MinIO 間の挙動差については **[`docs/tools.md`](../tools.md)** をご覧ください。

| カテゴリ | 数 | ツール一覧 |
| --- | :---: | --- |
| **[バケット管理・検査](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[オブジェクト操作・検査](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[マルチパートアップロード＆サーバー側結合](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[バージョニング](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock（WORM 保持・リーガルホールド）](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[バケットライフサイクル](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[バケット間レプリケーション](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[レプリケーション拡張とイベントリスニング（RustFS）](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[アクセス制御（ポリシー・パブリックアクセスブロック＆ACL）](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[サーバー側暗号化](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[バケット＆オブジェクトタグ管理](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[イベント通知](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[サーバーアクセスログ](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[静的ウェブサイトホスティング](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[リクエスト元払い（Request Payment）](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[転送アクセラレーション](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[バケット所有権コントロール](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[一時認証情報（STS）](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 Vectors（ベクターバケット、インデックス、クエリ）](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[管理（RustFS、--enable-admin 必須）](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[管理 IAM（RustFS、--enable-admin 必須）](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[バケット管理（RustFS、--enable-admin 必須）](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[バケット操作（RustFS、--enable-admin 必須）](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[運用管理：heal・リバランス・プール（RustFS、--enable-admin 必須）](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[リモート階層とターゲット（RustFS、--enable-admin 必須）](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[サイトレプリケーション（RustFS、--enable-admin 必須）](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[設定管理（RustFS、--enable-admin 必須）](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[KMS キー管理（RustFS、--enable-admin 必須）](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[診断・プラグイン・バッチジョブ（RustFS、--enable-admin 必須）](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[スキャナー・ILM 管理](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[OIDC・外部 ID プロバイダー管理](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[アカウント・権限・MFA 管理](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[プラグイン委任・オブジェクト ZIP ダウンロード](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Iceberg・S3 Tables カタログ管理](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ アーキテクチャ

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # エントリーポイント、CLI 解析、stdio MCP サーバー起動
│   ├── lib.rs                     # ライブラリエクスポートと公開 API
│   ├── config.rs                  # 設定管理、STS トークン、ガードレール用 CLI・環境変数オプション
│   ├── admin_client.rs             # RustFS 管理 API クライアント（HTTPS 対応トランスポート、SigV4 署名）
│   ├── server/                    # MCP プロトコル層
│   │   ├── mod.rs                 # ツール登録（rmcp tool_router）と 394 ツールハンドラ
│   │   ├── guard.rs               # 実行時の --read-only と --allowed-buckets 強制
│   │   ├── requests.rs            # ツールリクエスト型定義（JSON スキーマ）
│   │   ├── read_mode.rs           # get_object 読み込みモード処理
│   │   ├── download_mode.rs       # get_object ダウンロードモード処理
│   │   ├── format_error.rs        # 完全な SDK エラー原因チェーンの整形
│   │   ├── accelerate.rs          # 転送アクセラレーション応答注記
│   │   ├── lifecycle.rs           # ライフサイクルルールの可読サマリー生成
│   │   ├── object_lock.rs         # Object Lock 読み取り注記
│   │   ├── ownership_controls.rs  # バケット所有権コントロール応答注記
│   │   ├── policy_status.rs       # バケットポリシー公開ステータス注記
│   │   ├── public_access_block.rs # パブリックアクセスブロックのサマリーと注記
│   │   ├── replication.rs         # レプリケーションルールの可読サマリー生成
│   │   ├── request_payment.rs     # リクエスト元払いバックエンド差異注記
│   │   ├── restore.rs             # Glacier／アーカイブ復元注記
│   │   ├── select_content.rs      # S3 Select 応答フォーマット
│   │   └── shell_quote.rs         # サンプルコマンド用シェルエスケープ
│   └── s3_client/                 # S3 クライアント層（操作・ドメイン別モジュール）
│       ├── mod.rs                 # クライアント構築（STS セッショントークン含む）と操作の再エクスポート
│       ├── fake_s3.rs             # テスト専用：インプロセス S3 モックエンドポイント
│       ├── copy_source.rs         # copy_object と upload_part_copy 共通の x-amz-copy-source ヘッダ構築
│       ├── sts.rs                 # STS AssumeRole 一時認証情報
│       ├── accelerate/            # バケット転送アクセラレーション設定
│       ├── acl/                   # バケット・オブジェクト ACL（リードバック検証付き）
│       ├── bucket_admin/          # head_bucket、リージョン、ポリシー、ポリシーステータス、リクエスト元払い
│       ├── cors/                  # バケット CORS 設定
│       ├── encryption/            # デフォルトサーバー側暗号化
│       ├── lifecycle/             # 型付きライフサイクルルールとローカル検証
│       ├── logging/               # サーバーアクセスログ
│       ├── multipart_uploads/     # マルチパート管理と upload_part_copy
│       ├── notification/          # イベント通知設定
│       ├── object_lock/           # Object Lock 設定・保持期限・リーガルホールド
│       ├── ownership_controls/    # バケット所有権コントロール設定
│       ├── public_access_block/   # バケット パブリックアクセスブロック設定
│       ├── replication/           # 型付きレプリケーションルールとローカル検証
│       ├── tagging/               # バケット・オブジェクトタグセット
│       ├── versioning/            # バージョニング状態とオブジェクトバージョン
│       ├── website/               # 静的ウェブサイト設定
│       └── …                      # 個別操作ファイル（get_object, restore_object, select_object_content 等）
├── docs/
│   ├── tools.md                   # 全 394 ツールの完全パラメータリファレンス
│   └── i18n/                      # 多言語 README・利用ガイド（8 言語）
├── Dockerfile                     # ルート配置マルチステージ Dockerfile（io-uring 対応）
└── Cargo.toml                     # クレートメタデータ、Feature、cargo-binstall 設定
```

---

## 📄 ライセンス

[Apache License, Version 2.0](../../LICENSE) の下でライセンスされています。全文は [LICENSE](../../LICENSE) をご参照ください。

Copyright 2024–2026 RustFS, Inc.

**RustFS** は RustFS, Inc. の商標です。その他のすべての商標はそれぞれの所有者に帰属します。
