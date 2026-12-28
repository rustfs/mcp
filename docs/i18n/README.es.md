[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Administración completa de almacenamiento de objetos S3 para asistentes de IA — 394 herramientas MCP en un único binario Rust</strong>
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
  <a href="https://docs.rustfs.com/">📖 Documentación</a> ·
  <a href="../tools.md">🛠️ Referencia de las 394 herramientas</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 Reportar errores</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 Discusiones</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="./README.fr.md">Français</a> ·
  <a href="./README.de.md">Deutsch</a> ·
  <a href="./README.ja.md">日本語</a> ·
  <a href="./README.ko.md">한국어</a> ·
  <a href="./README.pt.md">Português</a> ·
  <strong>Español</strong> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ Inicio rápido

### Opción 1: Sin compilar con Docker (pega un solo bloque JSON)

Utiliza la imagen Docker multiarquitectura ya publicada (`rustfs/mcp:latest`, compatible con `linux/amd64` y `linux/arm64`) — sin toolchain de Rust ni pasos de compilación. Pega este bloque en la configuración de tu cliente MCP (Claude Desktop, Cursor, etc.):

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

> **Consejo para endpoints locales:** En macOS y Windows, `host.docker.internal:9000` conecta con un servidor RustFS/MinIO ejecutándose en el host. En Linux, añade `"--network", "host"` en `args` y usa `http://localhost:9000`. Omite `AWS_ENDPOINT_URL` para conectarte directamente a AWS S3.

> **Requisitos del endpoint:** Los ejemplos HTTP son para solicitudes S3 ordinarias. Consulta los [requisitos de HTTPS y de direcciones IP de loopback](../../README.md) antes de usar la API de administración, SSE-C, STS o URL prefirmadas.

### Opción 2: Instalar con Cargo (`crates.io`)

```bash
cargo install rustfs-mcp
```

A continuación, añádelo a la configuración de tu cliente MCP (Claude Desktop, Cursor, etc.):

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

Después, pide a tu asistente: **«lista mis buckets»** (o `"list my buckets"`).

---

## 🎯 ¿Por qué elegir RustFS MCP?

La mayoría de los servidores MCP para S3 se quedan en operaciones básicas de `list` / `get` / `put` / `delete`. **RustFS MCP Server** brinda a los agentes de IA administración y operación S3 reales de producción — **394 herramientas en 35 dominios** — dentro de un único binario Rust seguro en memoria, probado frente a **RustFS**, **AWS S3** y **MinIO**.

| Capacidad | Servidores MCP S3 habituales | RustFS MCP Server |
| --- | --- | --- |
| **Cobertura S3** | 5–10 herramientas CRUD básicas (`list`, `get`, `put`, `delete`) | **394 herramientas**: Public Access Block y estado de políticas, Bucket Ownership Controls, Transfer Acceleration, Restauración Glacier y S3 Select, Ciclo de vida (Lifecycle), Replicación entre buckets, Object Lock (WORM y Legal Hold), Carga multiparte y `upload_part_copy` en servidor, Versionado, Cifrado (SSE-S3/KMS/DSSE), Políticas de bucket y ACL verificadas tras escritura, CORS, Notificaciones de eventos, Registros de acceso, Sitios estáticos, Etiquetado, Request Payment, URLs prefirmadas, Escrituras condicionales y lecturas por rango, Credenciales temporales STS `assume_role`, Herramientas de la API de administración de RustFS (con `--enable-admin`) |
| **Seguridad y salvaguardas para IA** | Pocas o ninguna indicación para el cliente | **Anotaciones MCP completas** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), modo `--read-only` y lista permitida `--allowed-buckets` en servidor, soporte para tokens temporales STS (`--session-token`), validación local antes de mutar, verificación por relectura para ACL y eliminación de replicación, y cadena completa de errores del SDK (`{:#}`) |
| **Paridad multi-backend** | A menudo solo AWS o análisis frágil de errores | Normalizado entre **RustFS**, **AWS S3** y **MinIO** — gestiona con precisión las diferencias de cada backend (estados «no configurado» de Object Lock / Public Access Block / Ownership Controls, conservación de reglas de replicación de sitio en RustFS, detección de ACL no aplicadas, limpieza mediante PUT vacío) |
| **Despliegue y ejecución** | Entorno Python/Node y árbol de dependencias | Binario nativo único en **Rust** + archivos de lanzamiento precompilados (`cargo-binstall`) + imagen Docker multi-arch publicada (`linux/amd64`, `linux/arm64`), `io_uring` opcional en Linux, licencia **Apache-2.0** |

---

## 📦 Instalación

### 1. Docker (Imagen preconstruida — Recomendado)

Descarga la imagen oficial multiarquitectura desde Docker Hub (`linux/amd64` y `linux/arm64`):

```bash
docker pull rustfs/mcp:latest
# O fija una versión específica:
docker pull rustfs/mcp:0.9.6
```

Si quieres que tu asistente suba archivos locales (`upload_file`, `upload_part`) o guarde descargas (`get_object` en modo `download`) desde el contenedor, monta un directorio del host:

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

### 2. Binarios precompilados y `cargo-binstall`

Los paquetes precompilados y `SHA256SUMS` están publicados en [GitHub Releases](https://github.com/rustfs/mcp/releases) para:

- **Linux**: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (binarios estáticos)
- **macOS**: `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Windows**: `x86_64-pc-windows-msvc`

Descomprime el archivo y añade `rustfs-mcp` (o `rustfs-mcp.exe`) a tu `PATH`, o instálalo mediante [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo (`crates.io`)

Requiere Rust 1.85+ (Rust edition 2024).

```bash
# Instalación estándar (funciona directamente en Linux, macOS y Windows):
cargo install rustfs-mcp

# Opcional: habilitar soporte io-uring en Linux:
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. Compilar desde el código fuente

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Compilación release estándar (todas las plataformas)
cargo build --release -p rustfs-mcp

# Opcional: habilitar soporte io-uring en Linux
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# Binario generado:
./target/release/rustfs-mcp
```

### 5. Construir la imagen Docker localmente

El `Dockerfile` se encuentra en la raíz del repositorio:

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Compilación con Linux io-uring habilitado (por defecto)
docker build -t rustfs/mcp .

# O sin io-uring
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 Configuración de clientes MCP y guía de uso

### Ubicaciones de configuración de clientes

| Cliente | Archivo de configuración / Comando |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (global) o `.cursor/mcp.json` (proyecto) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (usa `"servers"` con `"type": "stdio"`) |
| **Claude Code** | CLI `claude mcp add` (ejemplo abajo) |

#### Claude Code (un solo comando CLI)

```bash
# Usando el binario instalado
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# O usando la imagen Docker (sin compilación)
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

#### Pasar opciones como argumentos CLI (alternativa a `env`)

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

### Opciones de configuración

Los argumentos CLI tienen prioridad sobre las variables de entorno. Ejecuta `rustfs-mcp --help` para ver todas las opciones.

| Opción CLI | Variable de entorno | Obligatorio | Por defecto | Descripción |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | Sí | — | Access Key ID de S3 / AWS |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | Sí | — | Secret Access Key de S3 / AWS |
| `--session-token` | `AWS_SESSION_TOKEN` | No | — | Token de sesión temporal AWS STS / IAM opcional |
| `--region` | `AWS_REGION` | No | `us-east-1` | Región para firmar peticiones S3 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | No | AWS S3 por defecto | URL de endpoint S3 personalizado (RustFS, MinIO, LocalStack, etc.) |
| `--force-path-style` | — | No | `false` (activado automáticamente en endpoints personalizados) | Fuerza direccionamiento S3 en estilo path-style |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | No | `false` | Oculta y bloquea todas las herramientas de mutación (incluido `get_object` en modo `download`); solo se atienden llamadas de lectura, listado y S3 Select |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | No | Todos los buckets | Lista permitida de buckets separados por comas aplicada a argumentos de herramientas, destinos de replicación y salida de `list_buckets`. Cuando se configura la lista, se ocultan `assume_role`, `admin_add_service_account` y `admin_add_user` y se bloquean sus llamadas. |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | No | `false` | Sirve las herramientas de la API de administración de RustFS (`admin_*`) en el endpoint que nombra `--admin-endpoint-url`; requieren credenciales de administrador y están ocultas por defecto |
| `--log-level` | `RUST_LOG` | No | `rustfs_mcp=info` | Filtro de registros (se escriben en `stderr` para no interferir con MCP stdio) |

### Ejemplos de prompts para probar

- **Exploración y auditoría de seguridad:** *«Lista mis buckets, comprueba Public Access Block, el estado público de la política, el versionado y el cifrado en `prod-data`, y muestra los 20 objetos más recientes en `reports/2026/`.»*
- **Consultar datos directamente (S3 Select):** *«Usa S3 Select para devolver las 10 primeras filas de error (`level = 'ERROR'`) de `logs/2026-12-01.csv.gz` en `app-logs`.»*
- **Ciclo de vida y restauración de archivos:** *«Inspecciona las reglas de lifecycle de `analytics-raw`, añade una regla que expire los objetos en `tmp/` tras 7 días y solicita una restauración `Standard` de 7 días para `archive/2024.parquet`.»*
- **Object Lock (cumplimiento WORM):** *«Crea un bucket con Object Lock llamado `audit-archive`, configura una retención predeterminada `GOVERNANCE` de 90 días y verifica la retención y el legal hold de `2026/q4.parquet`.»*
- **Replicación entre buckets:** *«Lee la configuración actual de replicación de `prod-assets` y crea una regla que replique los objetos etiquetados con `tier=critical` hacia `dr-assets`.»*
- **Archivos grandes y compartición:** *«Lista las cargas multiparte en curso en `media-uploads`, cancela las obsoletas y genera una URL prefirmada de descarga válida por 1 hora para `releases/app.tar.gz`.»*

### Solución de problemas

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: Solo ocurre al activar `--features io-uring` (o al instalar la versión heredada `v0.9.1`). Pasa `RUSTFLAGS="--cfg tokio_unstable"` al compilar con `--features io-uring`, u omite esa característica para una compilación estándar.
- **Docker no puede conectarse a `http://localhost:9000`**: Dentro de un contenedor, `localhost` apunta al propio contenedor. Usa `http://host.docker.internal:9000` en macOS/Windows, o añade `"--network", "host"` en `args` en Linux.
- **Rutas de archivo con Docker**: Para usar `upload_file`, `upload_part` o `get_object` (`mode: "download"`), monta tu carpeta local con `-v /ruta/local:/data` y utiliza rutas bajo `/data/...`.
- **Registros de depuración**: Configura `RUST_LOG=debug` o `--log-level debug`. Todos los registros salen por `stderr` y nunca alteran el flujo JSON-RPC `stdio`.

---

## 🛠️ Herramientas S3 compatibles (394 herramientas)

Cada herramienta incluye anotaciones MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`) para que el cliente decida automáticamente cuándo pedir confirmación. Consulta **[`docs/tools.md`](../tools.md)** para la referencia completa de parámetros, advertencias y comportamiento en RustFS / AWS S3 / MinIO de las 394 herramientas.

| Dominio | Cant. | Herramientas |
| --- | :---: | --- |
| **[Gestión e inspección de buckets](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Operaciones e inspección de objetos](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[Cargas multiparte y ensamblaje en servidor](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Versionado](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (Retención WORM y Legal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Ciclo de vida de buckets](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Replicación entre buckets](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Extensiones de replicación y escucha de eventos (RustFS)](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[Control de acceso (Políticas, Public Access Block y ACL)](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Cifrado en el servidor](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Etiquetado de buckets y objetos](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Notificaciones de eventos](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Registros de acceso del servidor](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Alojamiento de sitios estáticos](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Pago por el solicitante](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[Transfer Acceleration](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[Controles de propiedad de bucket (Ownership Controls)](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[Credenciales temporales (STS)](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 Vectors (buckets de vectores, índices y consultas)](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[Admin (RustFS, con --enable-admin)](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[Admin IAM (RustFS, con --enable-admin)](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[Gestión de buckets (RustFS, con --enable-admin)](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[Operaciones de buckets (RustFS, con --enable-admin)](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[Operaciones admin: heal, reequilibrio y pools (RustFS, con --enable-admin)](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[Tiers remotos y objetivos (RustFS, con --enable-admin)](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[Replicación de sitios (RustFS, con --enable-admin)](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[Configuración (RustFS, con --enable-admin)](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[Claves KMS (RustFS, con --enable-admin)](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[Diagnóstico, plugins y trabajos por lotes (RustFS, con --enable-admin)](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[Administración del escáner y operaciones de ILM](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[Administración de OIDC y proveedores de identidad externos](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[Cuentas, permisos y MFA](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[Delegación de complementos y descargas ZIP de objetos](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Administración del catálogo de Iceberg y S3 Tables](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ Arquitectura

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # Punto de entrada, análisis CLI e inicio MCP stdio
│   ├── lib.rs                     # Exportaciones de biblioteca y API pública
│   ├── config.rs                  # Gestión de configuración, token STS y opciones de salvaguarda CLI/env
│   ├── admin_client.rs             # Cliente de la API de administración de RustFS (transporte HTTPS, firmado con SigV4)
│   ├── server/                    # Capa de protocolo MCP
│   │   ├── mod.rs                 # Registro (rmcp tool_router) y 394 manejadores de herramientas
│   │   ├── guard.rs               # Aplicación en tiempo de ejecución de --read-only y --allowed-buckets
│   │   ├── requests.rs            # Tipos de payload de petición (esquemas JSON)
│   │   ├── read_mode.rs           # Modo lectura de get_object
│   │   ├── download_mode.rs       # Modo descarga de get_object
│   │   ├── format_error.rs        # Formateo de errores con cadena completa del SDK
│   │   ├── accelerate.rs          # Notas de respuesta para Transfer Acceleration
│   │   ├── lifecycle.rs           # Resúmenes legibles de reglas de lifecycle
│   │   ├── object_lock.rs         # Notas de lectura de Object Lock
│   │   ├── ownership_controls.rs  # Notas de respuesta para Bucket Ownership Controls
│   │   ├── policy_status.rs       # Notas sobre el estado público de políticas de bucket
│   │   ├── public_access_block.rs # Resúmenes y notas de Public Access Block
│   │   ├── replication.rs         # Resúmenes legibles de reglas de replicación
│   │   ├── request_payment.rs     # Notas por backend para Request Payment
│   │   ├── restore.rs             # Notas de restauración de Glacier/archivos
│   │   ├── select_content.rs      # Formateo de respuestas S3 Select
│   │   └── shell_quote.rs         # Escapado de shell para comandos de ejemplo
│   └── s3_client/                 # Capa S3: un módulo por operación/dominio S3
│       ├── mod.rs                 # Construcción del cliente (incluidos tokens STS) y reexportaciones
│       ├── fake_s3.rs             # Solo pruebas: endpoint S3 simulado en memoria
│       ├── copy_source.rs         # Constructor compartido del encabezado x-amz-copy-source (copia y copia de partes)
│       ├── sts.rs                 # Credenciales temporales STS AssumeRole
│       ├── accelerate/            # Configuración de Transfer Acceleration de bucket
│       ├── acl/                   # ACL de bucket y objeto (con verificación por relectura)
│       ├── bucket_admin/          # head_bucket, región, políticas, estado de política, request payment
│       ├── cors/                  # Configuración CORS de bucket
│       ├── encryption/            # Cifrado predeterminado en servidor
│       ├── lifecycle/             # Reglas de lifecycle tipadas y validación local
│       ├── logging/               # Registros de acceso del servidor
│       ├── multipart_uploads/     # Gestión multiparte y upload_part_copy
│       ├── notification/          # Configuraciones de notificaciones de eventos
│       ├── object_lock/           # Configuración Object Lock, retención y legal hold
│       ├── ownership_controls/    # Configuración de Bucket Ownership Controls
│       ├── public_access_block/   # Configuración de Bucket Public Access Block
│       ├── replication/           # Reglas de replicación tipadas y validación local
│       ├── tagging/               # Conjuntos de etiquetas de bucket y objeto
│       ├── versioning/            # Estado de versionado y versiones de objetos
│       ├── website/               # Configuración de sitio estático
│       └── …                      # Archivos por operación (get_object, restore_object, select_object_content, …)
├── docs/
│   ├── tools.md                   # Referencia completa de parámetros de las 394 herramientas
│   └── i18n/                      # README y guías de uso multilingües (8 idiomas)
├── Dockerfile                     # Dockerfile multietapa en la raíz (io-uring opcional)
└── Cargo.toml                     # Metadatos del crate, características y config cargo-binstall
```

---

## 📄 Licencia

Distribuido bajo la licencia [Apache License, Version 2.0](../../LICENSE) — consulta el archivo [LICENSE](../../LICENSE) para el texto completo.

Copyright 2024–2026 RustFS, Inc.

**RustFS** es una marca registrada de RustFS, Inc. Todas las demás marcas pertenecen a sus respectivos propietarios.
