[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>AI 어시스턴트를 위한 풀스택 S3 오브젝트 스토리지 관리·운영 서버 — 단일 Rust 바이너리에 482개 MCP 도구 탑재</strong>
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
  <a href="https://docs.rustfs.com/">📖 공식 문서</a> ·
  <a href="../tools.md">🛠️ 482개 도구 전체 레퍼런스</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 버그 제보</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 커뮤니티 토론</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="./README.fr.md">Français</a> ·
  <a href="./README.de.md">Deutsch</a> ·
  <a href="./README.ja.md">日本語</a> ·
  <strong>한국어</strong> ·
  <a href="./README.pt.md">Português</a> ·
  <a href="./README.es.md">Español</a> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ 빠른 시작

### 방법 1: Docker로 빌드 없이 바로 실행 (JSON 블록 하나만 붙여넣기)

이미 배포된 공식 멀티 아키텍처 Docker 이미지(`rustfs/mcp:latest`, `linux/amd64` 및 `linux/arm64` 지원)를 사용하면 Rust 툴체인이나 빌드 과정이 전혀 필요 없습니다. MCP 클라이언트(Claude Desktop, Cursor 등) 설정에 아래 JSON을 그대로 붙여넣으세요:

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

> **로컬 엔드포인트 팁:** macOS와 Windows에서는 `host.docker.internal:9000`으로 호스트의 RustFS/MinIO에 연결할 수 있습니다. Linux에서는 `args`에 `"--network", "host"`를 추가하고 `http://localhost:9000`을 사용하세요. AWS S3에 직접 연결할 경우 `AWS_ENDPOINT_URL`을 생략하면 됩니다.

> **엔드포인트 요구 사항:** HTTP 예시는 일반 S3 요청용입니다. 관리 API, SSE-C, STS 또는 사전 서명된 URL을 사용하기 전에 [HTTPS 및 루프백 IP 요구 사항](../../README.md)을 확인하세요.

### 방법 2: Cargo(`crates.io`)로 설치

```bash
cargo install rustfs-mcp
```

설치 후 MCP 클라이언트(Claude Desktop, Cursor 등) 설정에 아래 내용을 추가합니다:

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

그다음 AI 어시스턴트에게 **“내 버킷 목록 보여줘”**(또는 `"list my buckets"`)라고 요청해 보세요.

---

## 🎯 왜 RustFS MCP인가요?

대부분의 S3 MCP 서버는 단순한 `list` / `get` / `put` / `delete` 수준에 머물러 있습니다. **RustFS MCP Server**는 AI 에이전트가 실제 운영 환경의 S3 관리 및 데이터 작업을 수행할 수 있도록 **35개 영역, 총 482개 도구**를 메모리 안전한 단일 Rust 바이너리로 제공하며, **RustFS**, **AWS S3**, **MinIO** 백엔드 전반에서 검증되었습니다.

| 비교 항목 | 일반 S3 MCP 서버 | RustFS MCP Server |
| --- | --- | --- |
| **S3 지원 범위** | 5~10개의 기본 CRUD 도구(`list`, `get`, `put`, `delete`) | **482개 프로덕션 도구**: 퍼블릭 액세스 차단 및 정책 상태(Public Access Block & Policy Status), 버킷 소유권 제어(Ownership Controls), 전송 가속화(Transfer Acceleration), Glacier 복원 및 S3 Select, 수명 주기(Lifecycle), 버킷 간 복제(Replication), Object Lock(WORM 보존 및 법적 보존), 멀티파트 업로드 및 서버 측 `upload_part_copy`, 버전 관리, 서버 측 암호화(SSE-S3/KMS/DSSE), 버킷 정책 및 재조회 검증 ACL, CORS, 이벤트 알림, 액세스 로그, 정적 웹사이트, 태깅, 요청자 지불(Request Payment), 프리사인드 URL, 조건부 쓰기 및 범위 읽기, STS `assume_role` 임시 자격 증명, RustFS 관리 API 도구(`--enable-admin` 필요) |
| **AI 에이전트 안전장치** | 클라이언트 안전 힌트가 거의 없음 | 모든 도구에 **MCP 어노테이션**(`readOnlyHint`, `destructiveHint`, `idempotentHint`) 제공, 서버 측 `--read-only` 모드 및 `--allowed-buckets` 허용 목록, 임시 STS `--session-token` 지원, 변경 전 로컬 규칙 검증, ACL 및 복제 삭제 재조회 확인, 전체 SDK 오류 원인 체인(`{:#}`) 전달 |
| **멀티 백엔드 호환성** | AWS 전용이거나 오류 파싱이 불안정함 | **RustFS**, **AWS S3**, **MinIO** 간 동작 차이를 정규화(Object Lock / 퍼블릭 액세스 차단 / 버킷 소유권 제어 미설정 상태 통일, RustFS 사이트 복제 규칙 보존 감지, 미적용 ACL 판별, 빈 PUT 초기화) |
| **배포 및 런타임** | Python/Node 런타임 및 복잡한 의존성 트리 | 단일 네이티브 **Rust** 바이너리 + 사전 빌드 릴리스 아카이브(`cargo-binstall`) + 공식 멀티 아키텍처 Docker 이미지(`linux/amd64`, `linux/arm64`), 선택적 Linux `io_uring`, **Apache-2.0** 라이선스 |

---

## 📦 설치 방법

### 1. Docker (사전 빌드 공식 이미지 — 권장)

Docker Hub에서 공식 멀티 아키텍처 이미지(`linux/amd64`, `linux/arm64`)를 바로 내려받을 수 있습니다:

```bash
docker pull rustfs/mcp:latest
# 또는 특정 릴리스 버전 고정:
docker pull rustfs/mcp:0.9.6
```

컨테이너 안에서 로컬 파일을 업로드(`upload_file`, `upload_part`)하거나 로컬로 다운로드(`get_object`의 `download` 모드)하려면 호스트 디렉터리를 볼륨 마운트하세요:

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

### 2. 사전 빌드 바이너리 및 `cargo-binstall`

플랫폼별 사전 빌드 아카이브와 `SHA256SUMS`는 [GitHub Releases](https://github.com/rustfs/mcp/releases)에서 제공됩니다:

- **Linux**: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (정적 링크 바이너리)
- **macOS**: `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Windows**: `x86_64-pc-windows-msvc`

압축을 풀어 `rustfs-mcp`(또는 `rustfs-mcp.exe`)를 `PATH`에 추가하거나 [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall)로 즉시 설치할 수 있습니다:

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo (`crates.io`)

Rust 1.85 이상(Rust Edition 2024)이 필요합니다.

```bash
# 표준 설치 (Linux, macOS, Windows 모두 기본으로 동작):
cargo install rustfs-mcp

# 선택 사항: Linux io-uring 지원 활성화:
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. 소스에서 직접 빌드

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# 표준 릴리스 빌드 (모든 플랫폼)
cargo build --release -p rustfs-mcp

# 선택 사항: Linux io-uring 지원 활성화
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# 생성된 바이너리:
./target/release/rustfs-mcp
```

### 5. Docker 이미지 로컬 빌드

`Dockerfile`은 저장소 루트에 위치해 있습니다:

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Linux io-uring 활성화 빌드 (기본값)
docker build -t rustfs/mcp .

# io-uring 비활성화 빌드
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 MCP 클라이언트 설정 및 사용 가이드

### 주요 클라이언트 설정 경로

| 클라이언트 | 설정 파일 / 명령어 |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (전역) 또는 `.cursor/mcp.json` (프로젝트) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (최상위 `"servers"` 및 `"type": "stdio"` 사용) |
| **Claude Code** | `claude mcp add` CLI (아래 예시 참조) |

#### Claude Code (CLI 한 줄 등록)

```bash
# 설치된 바이너리 사용
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# 또는 Docker 이미지 사용 (빌드 불필요)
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

#### CLI 인자로 옵션 전달 (`env` 대안)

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

### 설정 옵션

명령줄 인자는 환경 변수보다 우선 적용됩니다. 전체 옵션은 `rustfs-mcp --help`로 확인할 수 있습니다.

| CLI 옵션 | 환경 변수 | 필수 여부 | 기본값 | 설명 |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | 예 | — | S3 / AWS Access Key ID |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | 예 | — | S3 / AWS Secret Access Key |
| `--session-token` | `AWS_SESSION_TOKEN` | 아니오 | — | 선택적 AWS STS / IAM 임시 세션 토큰 |
| `--region` | `AWS_REGION` | 아니오 | `us-east-1` | S3 요청 서명에 사용할 리전 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | 아니오 | AWS S3 기본값 | 사용자 지정 S3 엔드포인트 URL (RustFS, MinIO, LocalStack 등) |
| `--force-path-style` | — | 아니오 | `false` (커스텀 엔드포인트 시 자동 활성) | Path-Style S3 주소 지정 강제 |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | 아니오 | `false` | 모든 변경 도구를 숨기고 차단(`get_object`의 `download` 모드 포함); 읽기·목록·S3 Select 호출만 제공 |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | 아니오 | 모든 버킷 | 도구 인자, 복제 대상, `list_buckets` 출력에 적용되는 쉼표 구분 버킷 허용 목록. 허용 목록이 설정되면 `assume_role`, `admin_add_service_account`, `admin_add_user`가 숨겨지고 호출도 차단됩니다. |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | 아니오 | `false` | `--admin-endpoint-url`이 가리키는 엔드포인트로 RustFS 관리 API 도구(`admin_*`)를 제공. 관리자 등급 자격 증명이 필요하며 기본적으로 숨겨져 있음 |
| `--log-level` | `RUST_LOG` | 아니오 | `rustfs_mcp=info` | 로그 필터 (MCP `stdout`을 방해하지 않도록 `stderr`로 출력) |

### 추천 프롬프트 예시

- **조회 및 보안 감사:** *“내 버킷 목록을 보여주고, `prod-data`의 퍼블릭 액세스 차단, 정책 공개 상태, 버전 관리, 암호화를 확인한 뒤 `reports/2026/` 아래 최신 객체 20개를 알려줘.”*
- **데이터 제자리 쿼리 (S3 Select):** *“S3 Select로 `app-logs`의 `logs/2026-12-01.csv.gz`에서 처음 10개의 오류 행(`level = 'ERROR'`)을 반환해 줘.”*
- **수명 주기 및 아카이브 복원:** *“`analytics-raw`의 수명 주기 규칙을 확인하고, `tmp/` 접두사 객체를 7일 후 만료시키는 규칙을 추가하며, `archive/2024.parquet`에 7일 `Standard` 복원을 요청해 줘.”*
- **Object Lock (WORM 규정 준수):** *“Object Lock이 활성화된 `audit-archive` 버킷을 만들고 90일 `GOVERNANCE` 기본 보존 기간을 설정한 뒤 `2026/q4.parquet`의 보존 상태와 법적 보존 여부를 확인해 줘.”*
- **버킷 간 복제:** *“`prod-assets`의 현재 복제 설정을 조회하고 `tier=critical` 태그가 붙은 객체를 `dr-assets`로 복제하는 규칙을 추가해 줘.”*
- **대용량 파일 및 공유:** *“`media-uploads`에서 진행 중인 멀티파트 업로드를 조회해 오래된 업로드를 중단하고, `releases/app.tar.gz`에 대해 1시간 유효한 프리사인드 다운로드 URL을 만들어 줘.”*

### 문제 해결

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: `--features io-uring`을 명시적으로 지정(또는 구버전 `v0.9.1` 설치)한 경우에만 발생합니다. `--features io-uring`으로 빌드할 때는 `RUSTFLAGS="--cfg tokio_unstable"`을 지정하고, 표준 빌드에서는 해당 기능을 생략하세요.
- **Docker에서 `http://localhost:9000` 접속 불가**: 컨테이너 내부의 `localhost`는 컨테이너 자신을 가리킵니다. macOS/Windows에서는 `http://host.docker.internal:9000`을 사용하고, Linux에서는 `args`에 `"--network", "host"`를 추가하세요.
- **Docker 사용 시 로컬 파일 경로**: `upload_file`, `upload_part`, `get_object`(`mode: "download"`)를 호출할 때는 `-v /호스트/경로:/data`로 디렉터리를 마운트하고 `/data/...` 경로를 사용하세요.
- **디버그 로그 확인**: `RUST_LOG=debug` 또는 `--log-level debug`를 설정하세요. 모든 로그는 `stderr`로 출력되므로 MCP `stdio` JSON-RPC 통신을 깨뜨리지 않습니다.

---

## 🛠️ 지원하는 S3 도구 (총 482개)

모든 도구는 MCP 안전 어노테이션(`readOnlyHint`, `destructiveHint`, `idempotentHint`)을 포함하여 클라이언트가 사용자 확인 여부를 자동으로 판단할 수 있습니다. 482개 도구의 전체 파라미터, 경고 및 RustFS / AWS S3 / MinIO 백엔드별 동작 세부 사항은 **[`docs/tools.md`](../tools.md)**를 참조하세요.

| 영역 | 개수 | 도구 |
| --- | :---: | --- |
| **[버킷 관리 및 점검](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[객체 작업 및 검사](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[멀티파트 업로드 및 서버 측 조립](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[버전 관리](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM 보존 및 법적 보존)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[버킷 수명 주기](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[버킷 간 복제](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[복제 확장 및 이벤트 수신(RustFS)](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[접근 제어 (정책, 퍼블릭 액세스 차단 및 ACL)](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[서버 측 암호화](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[버킷 및 객체 태깅](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[이벤트 알림](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[서버 액세스 로깅](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[정적 웹사이트 호스팅](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[요청자 지불 (Request Payment)](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[전송 가속화](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[버킷 소유권 제어](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[임시 자격 증명(STS)](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 Vectors(벡터 버킷, 인덱스 및 쿼리)](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[관리(RustFS, --enable-admin 필요)](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[관리 IAM(RustFS, --enable-admin 필요)](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[버킷 관리(RustFS, --enable-admin 필요)](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[버킷 작업(RustFS, --enable-admin 필요)](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[운영 관리: heal·리밸런스·풀(RustFS, --enable-admin 필요)](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[원격 계층 및 대상(RustFS, --enable-admin 필요)](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[사이트 복제(RustFS, --enable-admin 필요)](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[구성 관리(RustFS, --enable-admin 필요)](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[KMS 키 관리(RustFS, --enable-admin 필요)](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[진단·플러그인·배치 작업(RustFS, --enable-admin 필요)](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[스캐너 및 ILM 관리](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[OIDC 및 외부 ID 공급자 관리](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[계정, 권한 및 MFA 관리](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[플러그인 위임 및 객체 ZIP 다운로드](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Iceberg 및 S3 Tables 카탈로그 관리](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ 아키텍처

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # 진입점, CLI 파싱 및 stdio MCP 서버 시작
│   ├── lib.rs                     # 라이브러리 익스포트 및 공개 API
│   ├── config.rs                  # 설정 관리, STS 토큰 및 안전장치 CLI/환경 변수 옵션
│   ├── admin_client.rs             # RustFS 관리 API 클라이언트(HTTPS 전송, SigV4 서명)
│   ├── server/                    # MCP 프로토콜 계층
│   │   ├── mod.rs                 # 도구 등록(rmcp tool_router) 및 482개 도구 핸들러
│   │   ├── guard.rs               # 런타임 --read-only 및 --allowed-buckets 강제 적용
│   │   ├── requests.rs            # 도구 요청 페이로드 타입 (JSON 스키마)
│   │   ├── read_mode.rs           # get_object 읽기 모드 처리
│   │   ├── download_mode.rs       # get_object 다운로드 모드 처리
│   │   ├── format_error.rs        # 전체 SDK 오류 원인 체인 포맷팅
│   │   ├── accelerate.rs          # 전송 가속화 응답 안내
│   │   ├── lifecycle.rs           # 수명 주기 규칙 요약 생성
│   │   ├── object_lock.rs         # Object Lock 조회 안내 메모
│   │   ├── ownership_controls.rs  # 버킷 소유권 제어 응답 안내
│   │   ├── policy_status.rs       # 버킷 정책 공개 상태 안내
│   │   ├── public_access_block.rs # 퍼블릭 액세스 차단 요약 및 안내
│   │   ├── replication.rs         # 복제 규칙 요약 생성
│   │   ├── request_payment.rs     # Request Payment 백엔드 안내
│   │   ├── restore.rs             # Glacier/아카이브 복원 안내
│   │   ├── select_content.rs      # S3 Select 응답 포맷팅
│   │   └── shell_quote.rs         # 예시 명령어용 셸 이스케이프
│   └── s3_client/                 # S3 계층: 작업/도메인별 모듈 분리
│       ├── mod.rs                 # 클라이언트 생성(STS 세션 토큰 포함) 및 작업 재익스포트
│       ├── fake_s3.rs             # 테스트 전용: 인프로세스 모의 S3 엔드포인트
│       ├── copy_source.rs         # copy_object와 upload_part_copy가 공유하는 x-amz-copy-source 헤더 빌더
│       ├── sts.rs                 # STS AssumeRole 임시 자격 증명
│       ├── accelerate/            # 버킷 전송 가속화 설정
│       ├── acl/                   # 버킷·객체 ACL (재조회 검증 포함)
│       ├── bucket_admin/          # head_bucket, 리전, 정책, 정책 상태, 요청자 지불
│       ├── cors/                  # 버킷 CORS 설정
│       ├── encryption/            # 기본 서버 측 암호화
│       ├── lifecycle/             # 타입화된 수명 주기 규칙 및 로컬 검증
│       ├── logging/               # 서버 액세스 로깅
│       ├── multipart_uploads/     # 멀티파트 관리 및 upload_part_copy
│       ├── notification/          # 이벤트 알림 설정
│       ├── object_lock/           # Object Lock 설정, 보존 기간, 법적 보존
│       ├── ownership_controls/    # 버킷 소유권 제어 설정
│       ├── public_access_block/   # 버킷 퍼블릭 액세스 차단 설정
│       ├── replication/           # 타입화된 복제 규칙 및 로컬 검증
│       ├── tagging/               # 버킷 및 객체 태그 세트
│       ├── versioning/            # 버전 관리 상태 및 객체 버전
│       ├── website/               # 정적 웹사이트 설정
│       └── …                      # 개별 작업 파일 (get_object, restore_object, select_object_content 등)
├── docs/
│   ├── tools.md                   # 전체 482개 도구 상세 파라미터 레퍼런스
│   └── i18n/                      # 다국어 README 및 사용 가이드 (8개 언어)
├── Dockerfile                     # 루트 멀티스테이지 Dockerfile (선택적 io-uring)
└── Cargo.toml                     # 크레이트 메타데이터, 피처 및 cargo-binstall 설정
```

---

## 📄 라이선스

[Apache License, Version 2.0](../../LICENSE) 라이선스를 따릅니다. 전문은 [LICENSE](../../LICENSE) 파일을 확인하세요.

Copyright 2024–2026 RustFS, Inc.

**RustFS**는 RustFS, Inc.의 상표입니다. 기타 모든 상표는 각 소유자의 자산입니다.
