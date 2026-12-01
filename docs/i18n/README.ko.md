[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>AI 어시스턴트를 위한 풀스택 S3 오브젝트 스토리지 관리·운영 서버 — 단일 Rust 바이너리에 68개 MCP 도구 탑재</strong>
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
  <a href="../tools.md">🛠️ 68개 도구 전체 레퍼런스</a> ·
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

### 방법 2: Cargo(`crates.io`)로 설치

```bash
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp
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

대부분의 S3 MCP 서버는 단순한 `list` / `get` / `put` / `delete` 수준에 머물러 있습니다. **RustFS MCP Server**는 AI 에이전트가 실제 운영 환경의 S3 관리 및 데이터 작업을 수행할 수 있도록 **15개 영역, 총 68개 도구**를 메모리 안전한 단일 Rust 바이너리로 제공하며, **RustFS**, **AWS S3**, **MinIO** 백엔드 전반에서 검증되었습니다.

| 비교 항목 | 일반 S3 MCP 서버 | RustFS MCP Server |
| --- | --- | --- |
| **S3 지원 범위** | 5~10개의 기본 CRUD 도구(`list`, `get`, `put`, `delete`) | **68개 프로덕션 도구**: 수명 주기(Lifecycle), 버킷 간 복제(Replication), Object Lock(WORM 보존 및 법적 보존), 멀티파트 업로드 및 서버 측 `upload_part_copy`, 버전 관리, 서버 측 암호화(SSE-S3/KMS/DSSE), 버킷 정책 및 재조회 검증 ACL, CORS, 이벤트 알림, 액세스 로그, 정적 웹사이트, 태깅, 요청자 지불(Request Payment), 프리사인드 URL, 바이트 범위·조건부 읽기 |
| **AI 에이전트 안전장치** | 클라이언트 안전 힌트가 거의 없음 | 모든 도구에 **MCP 어노테이션**(`readOnlyHint`, `destructiveHint`, `idempotentHint`) 제공, 변경 전 로컬 규칙 검증, ACL 및 복제 삭제 재조회 확인, 전체 SDK 오류 원인 체인(`{:#}`) 전달 |
| **멀티 백엔드 호환성** | AWS 전용이거나 오류 파싱이 불안정함 | **RustFS**, **AWS S3**, **MinIO** 간 동작 차이를 정규화(Object Lock 미설정 상태 통일, RustFS 사이트 복제 규칙 보존 감지, 미적용 ACL 판별, 빈 PUT 초기화) |
| **배포 및 런타임** | Python/Node 런타임 및 복잡한 의존성 트리 | 단일 네이티브 **Rust** 바이너리 + 공식 멀티 아키텍처 Docker 이미지(`linux/amd64`, `linux/arm64`), 선택적 Linux `io_uring`, **Apache-2.0** 라이선스 |

---

## 📦 설치 방법

### 1. Docker (사전 빌드 공식 이미지 — 권장)

Docker Hub에서 공식 멀티 아키텍처 이미지(`linux/amd64`, `linux/arm64`)를 바로 내려받을 수 있습니다:

```bash
docker pull rustfs/mcp:latest
# 또는 특정 릴리스 버전 고정:
docker pull rustfs/mcp:0.9.1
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

이 브랜치 이후의 릴리스부터 [GitHub Releases](https://github.com/rustfs/mcp/releases)에서 아래 플랫폼별 사전 빌드 압축 파일과 `SHA256SUMS`를 제공합니다:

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
# 현재 crates.io 릴리스 (v0.9.1은 기본적으로 io-uring이 켜져 있어 tokio_unstable 필요):
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp

# v0.9.1을 io-uring / tokio_unstable 없이 설치 (macOS 및 Windows 권장):
cargo install rustfs-mcp --no-default-features
```

> **향후 릴리스 안내:** `main` 브랜치 및 `v0.9.1` 이후 버전에서는 `io-uring`이 선택 기능(`default = []`)으로 변경되어 모든 플랫폼에서 `cargo install rustfs-mcp`만으로 설치됩니다. Linux에서 `io_uring`을 활성화하려면 `RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring`을 사용하세요.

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
| `--region` | `AWS_REGION` | 아니오 | `us-east-1` | S3 요청 서명에 사용할 리전 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | 아니오 | AWS S3 기본값 | 사용자 지정 S3 엔드포인트 URL (RustFS, MinIO, LocalStack 등) |
| `--force-path-style` | — | 아니오 | `false` (커스텀 엔드포인트 시 자동 활성) | Path-Style S3 주소 지정 강제 |
| `--log-level` | `RUST_LOG` | 아니오 | `rustfs_mcp_server=info` | 로그 필터 (MCP `stdout`을 방해하지 않도록 `stderr`로 출력) |

### 추천 프롬프트 예시

- **조회 및 점검:** *“내 버킷 목록을 보여주고, `prod-data`에 버전 관리와 암호화가 켜져 있는지 확인한 뒤 `reports/2026/` 아래 최신 객체 20개를 알려줘.”*
- **수명 주기 자동화:** *“`analytics-raw`의 수명 주기 규칙을 확인하고, `tmp/` 접두사 객체를 7일 후 만료시키고 미완료 멀티파트 업로드를 3일 후 중단하는 규칙을 추가해 줘.”*
- **Object Lock (WORM 규정 준수):** *“Object Lock이 활성화된 `audit-archive` 버킷을 만들고 90일 `GOVERNANCE` 기본 보존 기간을 설정한 뒤 `2026/q4.parquet`의 보존 상태와 법적 보존 여부를 확인해 줘.”*
- **버킷 간 복제:** *“`prod-assets`의 현재 복제 설정을 조회하고 `tier=critical` 태그가 붙은 객체를 `dr-assets`로 복제하는 규칙을 추가해 줘.”*
- **대용량 파일 및 공유:** *“`media-uploads`에서 진행 중인 멀티파트 업로드를 조회해 오래된 업로드를 중단하고, `releases/app.tar.gz`에 대해 1시간 유효한 프리사인드 다운로드 URL을 만들어 줘.”*

### 문제 해결

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: `v0.9.1`에서는 `RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp`를 실행하거나 `cargo install rustfs-mcp --no-default-features`로 `io-uring`을 비활성화하세요.
- **Docker에서 `http://localhost:9000` 접속 불가**: 컨테이너 내부의 `localhost`는 컨테이너 자신을 가리킵니다. macOS/Windows에서는 `http://host.docker.internal:9000`을 사용하고, Linux에서는 `args`에 `"--network", "host"`를 추가하세요.
- **Docker 사용 시 로컬 파일 경로**: `upload_file`, `upload_part`, `get_object`(`mode: "download"`)를 호출할 때는 `-v /호스트/경로:/data`로 디렉터리를 마운트하고 `/data/...` 경로를 사용하세요.
- **디버그 로그 확인**: `RUST_LOG=debug` 또는 `--log-level debug`를 설정하세요. 모든 로그는 `stderr`로 출력되므로 MCP `stdio` JSON-RPC 통신을 깨뜨리지 않습니다.

---

## 🛠️ 지원하는 S3 도구 (총 68개)

모든 도구는 MCP 안전 어노테이션(`readOnlyHint`, `destructiveHint`, `idempotentHint`)을 포함하여 클라이언트가 사용자 확인 여부를 자동으로 판단할 수 있습니다. 68개 도구의 전체 파라미터, 경고 및 RustFS / AWS S3 / MinIO 백엔드별 동작 세부 사항은 **[`docs/tools.md`](../tools.md)**를 참조하세요.

| 영역 | 개수 | 도구 |
| --- | :---: | --- |
| **[버킷 관리 및 점검](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[객체 작업 및 검사](../tools.md#object-operations--inspection)** | 10 | `list_objects`, `get_object`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `presigned_url`, `delete_object`, `delete_objects` |
| **[멀티파트 업로드 및 서버 측 조립](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[버전 관리](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM 보존 및 법적 보존)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[버킷 수명 주기](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[버킷 간 복제](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[접근 제어 (정책 및 ACL)](../tools.md#access-control-bucket-policies--acls)** | 7 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[서버 측 암호화](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[버킷 및 객체 태깅](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[이벤트 알림](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[서버 액세스 로깅](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[정적 웹사이트 호스팅](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[요청자 지불 (Request Payment)](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |

---

## 🏗️ 아키텍처

```text
rustfs-mcp/
├── src/
│   ├── main.rs                # 진입점, CLI 파싱 및 stdio MCP 서버 시작
│   ├── lib.rs                 # 라이브러리 익스포트 및 공개 API
│   ├── config.rs              # 설정 관리 및 CLI/환경 변수 옵션
│   ├── server/                # MCP 프로토콜 계층
│   │   ├── mod.rs             # 도구 등록(rmcp tool_router) 및 68개 도구 핸들러
│   │   ├── requests.rs        # 도구 요청 페이로드 타입 (JSON 스키마)
│   │   ├── read_mode.rs       # get_object 읽기 모드 처리
│   │   ├── download_mode.rs   # get_object 다운로드 모드 처리
│   │   ├── format_error.rs    # 전체 SDK 오류 원인 체인 포맷팅
│   │   ├── lifecycle.rs       # 수명 주기 규칙 요약 생성
│   │   ├── object_lock.rs     # Object Lock 조회 안내 메모
│   │   ├── replication.rs     # 복제 규칙 요약 생성
│   │   ├── request_payment.rs # Request Payment 백엔드 안내
│   │   └── shell_quote.rs     # 예시 명령어용 셸 이스케이프
│   └── s3_client/             # S3 계층: 작업/도메인별 모듈 분리
│       ├── mod.rs             # 클라이언트 생성 및 작업 재익스포트
│       ├── fake_s3.rs         # 테스트 전용: 인프로세스 모의 S3 엔드포인트
│       ├── bucket_admin/      # head_bucket, 리전, 정책, 요청자 지불
│       ├── acl/               # 버킷·객체 ACL (재조회 검증 포함)
│       ├── cors/              # 버킷 CORS 설정
│       ├── encryption/        # 기본 서버 측 암호화
│       ├── lifecycle/         # 타입화된 수명 주기 규칙 및 로컬 검증
│       ├── logging/           # 서버 액세스 로깅
│       ├── multipart_uploads/ # 멀티파트 관리 및 upload_part_copy
│       ├── notification/      # 이벤트 알림 설정
│       ├── object_lock/       # Object Lock 설정, 보존 기간, 법적 보존
│       ├── replication/       # 타입화된 복제 규칙 및 로컬 검증
│       ├── tagging/           # 버킷 및 객체 태그 세트
│       ├── versioning/        # 버전 관리 상태 및 객체 버전
│       ├── website/           # 정적 웹사이트 설정
│       └── …                  # 개별 작업 파일 (get_object, upload_file, presigned_url 등)
├── docs/
│   ├── tools.md               # 전체 68개 도구 상세 파라미터 레퍼런스
│   └── i18n/                  # 다국어 README 및 사용 가이드 (8개 언어)
├── Dockerfile                 # 루트 멀티스테이지 Dockerfile (선택적 io-uring)
└── Cargo.toml                 # 크레이트 메타데이터, 피처 및 cargo-binstall 설정
```

---

## 📄 라이선스

[Apache License, Version 2.0](../../LICENSE) 라이선스를 따릅니다. 전문은 [LICENSE](../../LICENSE) 파일을 확인하세요.

Copyright 2024–2026 RustFS, Inc.

**RustFS**는 RustFS, Inc.의 상표입니다. 기타 모든 상표는 각 소유자의 자산입니다.
