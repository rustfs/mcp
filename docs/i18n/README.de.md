[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Umfassende S3-Administration und Objektspeicher-Operationen für KI-Assistenten — 108 MCP-Tools in einer einzigen Rust-Binary</strong>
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
  <a href="https://docs.rustfs.com/">📖 Dokumentation</a> ·
  <a href="../tools.md">🛠️ Referenz aller 108 Tools</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 Fehlerberichte</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 Diskussionen</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="./README.fr.md">Français</a> ·
  <strong>Deutsch</strong> ·
  <a href="./README.ja.md">日本語</a> ·
  <a href="./README.ko.md">한국어</a> ·
  <a href="./README.pt.md">Português</a> ·
  <a href="./README.es.md">Español</a> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ Schnellstart

### Option 1: Sofortstart mit Docker ohne Build (ein JSON-Block genügt)

Nutzen Sie das offizielle Multi-Arch-Docker-Image (`rustfs/mcp:latest` für `linux/amd64` und `linux/arm64`) — ganz ohne Rust-Toolchain oder lokale Kompilierung. Fügen Sie diesen Block in Ihre MCP-Client-Konfiguration ein (Claude Desktop, Cursor usw.):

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

> **Hinweis für lokale Endpunkte:** Unter macOS und Windows erreicht `host.docker.internal:9000` einen lokal auf dem Host laufenden RustFS-/MinIO-Server. Unter Linux fügen Sie `"--network", "host"` zu `args` hinzu und verwenden `http://localhost:9000`. Für direktes AWS S3 lassen Sie `AWS_ENDPOINT_URL` weg.

### Option 2: Installation über Cargo (`crates.io`)

```bash
cargo install rustfs-mcp
```

Fügen Sie anschließend die Konfiguration in Ihren MCP-Client ein (Claude Desktop, Cursor usw.):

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

Fragen Sie Ihren Assistenten anschließend: **„Liste meine Buckets auf“** (oder `"list my buckets"`).

---

## 🎯 Warum RustFS MCP?

Die meisten S3-MCP-Server beschränken sich auf einfache `list`-/ `get`-/ `put`-/ `delete`-Wrapper. **RustFS MCP Server** stellt KI-Agenten produktionsreife S3-Administration und Datenoperationen bereit — **108 Tools in 21 Fachbereichen** — gebündelt in einer einzigen speichersicheren Rust-Binary, getestet gegen **RustFS**, **AWS S3** und **MinIO**.

| Merkmal | Übliche S3-MCP-Server | RustFS MCP Server |
| --- | --- | --- |
| **S3-Funktionsumfang** | 5–10 einfache CRUD-Tools (`list`, `get`, `put`, `delete`) | **108 Tools**: Public Access Block & Policy-Status, Bucket Ownership Controls, Transfer Acceleration, Glacier-Wiederherstellung & S3 Select, Lifecycle-Regeln, Bucket-Replikation, Object Lock (WORM & Legal Hold), Multipart-Uploads inkl. serverseitigem `upload_part_copy`, Versionierung, Verschlüsselung (SSE-S3/KMS/DSSE), Bucket-Policies & rückgelesene ACLs, CORS, Event-Benachrichtigungen, Zugriffsprotokolle, Statische Websites, Tagging, Request Payment, Presigned URLs, Bedingte Schreibvorgänge & Byte-Range-Lesezugriffe, Temporäre STS-Anmeldeinformationen via `assume_role`, RustFS-Admin-API-Tools (mit `--enable-admin`) |
| **KI-Sicherheit & Leitplanken** | Kaum oder keine Client-Hinweise | Vollständige **MCP-Tool-Annotationen** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), serverseitiger `--read-only`-Modus und `--allowed-buckets`-Allowlist, Unterstützung für temporäre STS-`--session-token`, lokale Vorab-Validierung vor Änderungen, Rücklese-Prüfung für ACLs und Replikations-Löschungen sowie vollständige SDK-Fehlerketten (`{:#}`) |
| **Multi-Backend-Parität** | Oft nur AWS oder fragiles Fehler-Parsing | Vereinheitlicht für **RustFS**, **AWS S3** und **MinIO** — behandelt Backend-Unterschiede sauber (nicht konfigurierte Zustände für Object Lock / Public Access Block / Ownership Controls, Erhalt von RustFS-Site-Replikationsregeln, Erkennung nicht durchgesetzter ACLs, Leeren per leerem PUT) |
| **Deployment & Runtime** | Python-/Node-Laufzeitumgebung & Abhängigkeiten | Einzelne native **Rust**-Binary + vorkompilierte Release-Archive (`cargo-binstall`) + veröffentlichtes Multi-Arch-Docker-Image (`linux/amd64`, `linux/arm64`), optionales Linux `io_uring`, **Apache-2.0**-Lizenz |

---

## 📦 Installation

### 1. Docker (Vorgefertigtes Image — Empfohlen)

Laden Sie das offizielle Multi-Architektur-Image von Docker Hub (`linux/amd64` und `linux/arm64`):

```bash
docker pull rustfs/mcp:latest
# Oder eine feste Release-Version verwenden:
docker pull rustfs/mcp:0.9.3
```

Wenn Ihr Assistent lokale Dateien hochladen (`upload_file`, `upload_part`) oder Downloads lokal speichern (`get_object` im `download`-Modus) soll, binden Sie ein Host-Verzeichnis ein:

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

### 2. Vorkompilierte Release-Binaries & `cargo-binstall`

Vorkompilierte Archive samt `SHA256SUMS` werden auf [GitHub Releases](https://github.com/rustfs/mcp/releases) veröffentlicht für:

- **Linux**: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (statische Binaries)
- **macOS**: `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Windows**: `x86_64-pc-windows-msvc`

Entpacken Sie das Archiv und legen Sie `rustfs-mcp` (bzw. `rustfs-mcp.exe`) in Ihren `PATH`, oder installieren Sie direkt über [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo (`crates.io`)

Erfordert Rust 1.85+ (Rust Edition 2024).

```bash
# Standardinstallation (funktioniert direkt unter Linux, macOS und Windows):
cargo install rustfs-mcp

# Optional: Linux io-uring-Unterstützung aktivieren:
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. Aus dem Quellcode kompilieren

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Standard-Release-Build (alle Plattformen)
cargo build --release -p rustfs-mcp

# Optional: Linux io-uring aktivieren
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# Kompilierte Binary:
./target/release/rustfs-mcp
```

### 5. Docker-Image lokal bauen

Das `Dockerfile` liegt direkt im Repository-Wurzelverzeichnis:

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Build mit aktiviertem Linux io-uring (Standard)
docker build -t rustfs/mcp .

# Oder ohne io-uring
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 MCP-Client-Konfiguration & Nutzungshandbuch

### Konfigurationspfade gängiger Clients

| Client | Konfigurationsdatei / Befehl |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (global) oder `.cursor/mcp.json` (Projekt) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (verwendet `"servers"` mit `"type": "stdio"`) |
| **Claude Code** | CLI `claude mcp add` (Beispiel siehe unten) |

#### Claude Code (CLI-Einzeiler)

```bash
# Mit installierter Binary
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# Oder direkt per Docker-Image (ohne Build)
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

#### Optionen als CLI-Argumente übergeben (Alternative zu `env`)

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

### Konfigurationsoptionen

CLI-Argumente haben Vorrang vor Umgebungsvariablen. Mit `rustfs-mcp --help` werden alle Optionen angezeigt.

| CLI-Option | Umgebungsvariable | Pflicht | Standardwert | Beschreibung |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | Ja | — | S3- / AWS-Access-Key-ID |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | Ja | — | S3- / AWS-Secret-Access-Key |
| `--session-token` | `AWS_SESSION_TOKEN` | Nein | — | Optionales temporäres AWS-STS- / IAM-Sitzungstoken |
| `--region` | `AWS_REGION` | Nein | `us-east-1` | Region für S3-Anfragesignaturen |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | Nein | AWS-S3-Standard | Benutzerdefinierte S3-Endpunkt-URL (RustFS, MinIO, LocalStack usw.) |
| `--force-path-style` | — | Nein | `false` (bei eigenem Endpunkt automatisch aktiv) | Erzwingt Path-Style-Adressierung |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | Nein | `false` | Blendet alle schreibenden Tools aus und blockiert sie (einschließlich `get_object` im `download`-Modus); nur Lese-, Listen- und S3-Select-Aufrufe werden ausgeführt |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | Nein | Alle Buckets | Kommagetrennte Bucket-Allowlist, durchgesetzt bei Tool-Argumenten, Replikationszielen und der Ausgabe von `list_buckets`. Bei gesetzter Liste werden `assume_role`, `admin_add_service_account` und `admin_add_user` ausgeblendet und ihre Aufrufe blockiert. |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | Nein | `false` | Stellt die RustFS-Admin-API-Tools (`admin_*`) über den von `--endpoint-url` benannten Endpunkt bereit; sie benötigen Admin-Anmeldeinformationen und sind standardmäßig ausgeblendet |
| `--log-level` | `RUST_LOG` | Nein | `rustfs_mcp=info` | Log-Filter (Ausgabe erfolgt auf `stderr`, damit `stdout` für MCP stdio sauber bleibt) |

### Beispiel-Prompts zum Ausprobieren

- **Übersicht & Sicherheitsprüfung:** *„Liste meine Buckets auf, prüfe Public Access Block, den öffentlichen Policy-Status, Versionierung und Verschlüsselung auf `prod-data` und zeige die 20 neuesten Objekte unter `reports/2026/`.“*
- **Daten direkt abfragen (S3 Select):** *„Nutze S3 Select, um die ersten 10 Fehlerzeilen (`level = 'ERROR'`) aus `logs/2026-12-01.csv.gz` in `app-logs` zurückzugeben.“*
- **Lifecycle & Archiv-Wiederherstellung:** *„Prüfe die Lifecycle-Regeln von `analytics-raw`, füge eine Regel hinzu, die Objekte unter `tmp/` nach 7 Tagen ablaufen lässt, und fordere eine 7-tägige `Standard`-Wiederherstellung für `archive/2024.parquet` an.“*
- **Object Lock (WORM-Compliance):** *„Erstelle einen Bucket `audit-archive` mit aktiviertem Object Lock, konfiguriere eine Standard-Aufbewahrungsfrist von 90 Tagen im Modus `GOVERNANCE` und prüfe Retention und Legal Hold von `2026/q4.parquet`.“*
- **Bucket-übergreifende Replikation:** *„Lies die aktuelle Replikationskonfiguration von `prod-assets` aus und richte eine Regel ein, die Objekte mit dem Tag `tier=critical` nach `dr-assets` repliziert.“*
- **Große Dateien & Teilen:** *„Liste laufende Multipart-Uploads in `media-uploads` auf, brich verwaiste Uploads ab und erzeuge eine 1 Stunde gültige Presigned-Download-URL für `releases/app.tar.gz`.“*

### Fehlerbehebung

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: Tritt nur auf, wenn `--features io-uring` explizit aktiviert wird (oder die ältere `v0.9.1` installiert wird). Übergeben Sie `RUSTFLAGS="--cfg tokio_unstable"` beim Bauen mit `--features io-uring` oder lassen Sie das Feature für einen Standard-Build weg.
- **Docker erreicht `http://localhost:9000` nicht**: Innerhalb eines Containers zeigt `localhost` auf den Container selbst. Verwenden Sie unter macOS/Windows `http://host.docker.internal:9000` oder fügen Sie unter Linux `"--network", "host"` in `args` hinzu.
- **Dateipfade mit Docker**: Für `upload_file`, `upload_part` oder `get_object` (`mode: "download"`) binden Sie das lokale Verzeichnis per `-v /pfad/lokal:/data` ein und referenzieren `/data/...`.
- **Debug-Logs**: Setzen Sie `RUST_LOG=debug` oder `--log-level debug`. Alle Logs erscheinen auf `stderr` und stören den MCP-`stdio`-JSON-RPC-Strom nicht.

---

## 🛠️ Unterstützte S3-Tools (108 Tools)

Jedes Tool enthält MCP-Annotationen (`readOnlyHint`, `destructiveHint`, `idempotentHint`), damit MCP-Clients automatisch entscheiden können, wann eine Bestätigung erforderlich ist. Vollständige Parameterbeschreibungen, Warnhinweise und Backend-Hinweise zu RustFS / AWS S3 / MinIO für alle 108 Tools finden Sie in **[`docs/tools.md`](../tools.md)**.

| Bereich | Anzahl | Tools |
| --- | :---: | --- |
| **[Bucket-Verwaltung & Inspektion](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Objekt-Operationen & Inspektion](../tools.md#object-operations--inspection)** | 12 | `list_objects`, `get_object`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `delete_object`, `delete_objects` |
| **[Multipart-Uploads & serverseitige Zusammensetzung](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Versionierung](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM-Retention & Legal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Bucket-Lifecycle](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Bucket-Replikation](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Zugriffskontrolle (Policies, Public Access Block & ACLs)](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Serverseitige Verschlüsselung](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Bucket- & Objekt-Tagging](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Ereignisbenachrichtigungen](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Server-Zugriffsprotokollierung](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Statisches Website-Hosting](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Request Payment](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[Transfer Acceleration](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[Bucket Ownership Controls](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[Temporäre Anmeldeinformationen (STS)](../tools.md#temporary-credentials-sts)** | 1 | `assume_role` |
| **[Admin (RustFS, mit --enable-admin)](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[Admin-IAM (RustFS, mit --enable-admin)](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 14 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_list_service_accounts`, `admin_delete_service_account` |
| **[Bucket-Verwaltung (RustFS, mit --enable-admin)](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 8 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_list_tiers`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns` |

---

## 🏗️ Architektur

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # Einstiegspunkt, CLI-Parsing und stdio-MCP-Serverstart
│   ├── lib.rs                     # Bibliotheks-Exporte und öffentliche API
│   ├── config.rs                  # Konfigurationsverwaltung, STS-Token und Leitplanken-CLI-/Env-Optionen
│   ├── admin_client.rs             # RustFS-Admin-API-Client (HTTPS-fähiger Transport, SigV4-signiert)
│   ├── server/                    # MCP-Protokollschicht
│   │   ├── mod.rs                 # Tool-Registrierung (rmcp tool_router) und 108 Tool-Handler
│   │   ├── guard.rs               # Laufzeit-Durchsetzung von --read-only und --allowed-buckets
│   │   ├── requests.rs            # Request-Payload-Typen (JSON-Schemas)
│   │   ├── read_mode.rs           # Lesemodus für get_object
│   │   ├── download_mode.rs       # Download-Modus für get_object
│   │   ├── format_error.rs        # Fehlerformatierung mit vollständiger SDK-Ursachenkette
│   │   ├── accelerate.rs          # Antwort-Hinweise für Transfer Acceleration
│   │   ├── lifecycle.rs           # Lesbare Lifecycle-Regel-Zusammenfassungen
│   │   ├── object_lock.rs         # Hinweise für Object-Lock-Lesezugriffe
│   │   ├── ownership_controls.rs  # Antwort-Hinweise für Bucket Ownership Controls
│   │   ├── policy_status.rs       # Hinweise zum öffentlichen Policy-Status von Buckets
│   │   ├── public_access_block.rs # Zusammenfassungen und Hinweise zu Public Access Block
│   │   ├── replication.rs         # Lesbare Replikations-Zusammenfassungen
│   │   ├── request_payment.rs     # Backend-Hinweise für Request Payment
│   │   ├── restore.rs             # Hinweise für Glacier-/Archiv-Wiederherstellungen
│   │   ├── select_content.rs      # Antwortformatierung für S3 Select
│   │   └── shell_quote.rs         # Shell-Escaping für Beispielbefehle
│   └── s3_client/                 # S3-Schicht: ein Modul pro S3-Operation/Domäne
│       ├── mod.rs                 # Client-Erstellung (inkl. STS-Sitzungstokens) und Re-Exporte
│       ├── fake_s3.rs             # Nur Tests: In-Process-S3-Endpunkt mit geskripteten Antworten
│       ├── copy_source.rs         # Gemeinsamer x-amz-copy-source-Header-Builder (Copy & Part Copy)
│       ├── sts.rs                 # Temporäre Anmeldeinformationen via STS AssumeRole
│       ├── accelerate/            # Bucket-Transfer-Acceleration-Konfiguration
│       ├── acl/                   # Bucket- und Objekt-ACLs (mit Rücklese-Prüfung)
│       ├── bucket_admin/          # head_bucket, Region, Policies, Policy-Status, Request Payment
│       ├── cors/                  # Bucket-CORS-Konfiguration
│       ├── encryption/            # Standard-Serverseitige Verschlüsselung
│       ├── lifecycle/             # Typisierte Lifecycle-Regeln und lokale Validierung
│       ├── logging/               # Server-Zugriffsprotokollierung
│       ├── multipart_uploads/     # Multipart-Verwaltung und upload_part_copy
│       ├── notification/          # Ereignisbenachrichtigungs-Konfiguration
│       ├── object_lock/           # Object-Lock-Konfiguration, Retention und Legal Hold
│       ├── ownership_controls/    # Bucket-Ownership-Controls-Konfiguration
│       ├── public_access_block/   # Bucket-Public-Access-Block-Konfiguration
│       ├── replication/           # Typisierte Replikationsregeln und lokale Validierung
│       ├── tagging/               # Bucket- und Objekt-Tag-Sets
│       ├── versioning/            # Versionierungsstatus und Objektversionen
│       ├── website/               # Statische Website-Konfiguration
│       └── …                      # Einzeloperations-Module (get_object, restore_object, select_object_content, …)
├── docs/
│   ├── tools.md                   # Vollständige Parameterreferenz für alle 108 Tools
│   └── i18n/                      # Mehrsprachige README- & Nutzungsanleitungen (8 Sprachen)
├── Dockerfile                     # Multi-Stage-Dockerfile im Root (optionales io-uring)
└── Cargo.toml                     # Crate-Metadaten, Features und cargo-binstall-Konfiguration
```

---

## 📄 Lizenz

Lizenziert unter der [Apache License, Version 2.0](../../LICENSE) — der vollständige Lizenztext befindet sich in [LICENSE](../../LICENSE).

Copyright 2024–2026 RustFS, Inc.

**RustFS** ist eine Marke von RustFS, Inc. Alle anderen Marken sind Eigentum ihrer jeweiligen Inhaber.
