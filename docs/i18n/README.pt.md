[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Administração completa de armazenamento de objetos S3 para assistentes de IA — 482 ferramentas MCP em um único binário Rust</strong>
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
  <a href="https://docs.rustfs.com/">📖 Documentação</a> ·
  <a href="../tools.md">🛠️ Referência das 482 ferramentas</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 Reportar bugs</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 Discussões</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="./README.fr.md">Français</a> ·
  <a href="./README.de.md">Deutsch</a> ·
  <a href="./README.ja.md">日本語</a> ·
  <a href="./README.ko.md">한국어</a> ·
  <strong>Português</strong> ·
  <a href="./README.es.md">Español</a> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ Início rápido

### Opção 1: Sem compilação com Docker (cole um único bloco JSON)

Use a imagem Docker multiarquitetura publicada (`rustfs/mcp:latest`, compatível com `linux/amd64` e `linux/arm64`) — sem precisar de toolchain Rust nem build local. Cole este bloco na configuração do seu cliente MCP (Claude Desktop, Cursor, etc.):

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

> **Dica para endpoint local:** No macOS e Windows, `host.docker.internal:9000` acessa um servidor RustFS/MinIO em execução no host. No Linux, adicione `"--network", "host"` em `args` e use `http://localhost:9000`. Para conectar diretamente ao AWS S3, basta omitir `AWS_ENDPOINT_URL`.

> **Requisitos do endpoint:** Os exemplos HTTP são para solicitações comuns do S3. Consulte os [requisitos de HTTPS e endereços IP de loopback](../../README.md) antes de usar a API administrativa, SSE-C, STS ou URLs pré-assinadas.

### Opção 2: Instalar via Cargo (`crates.io`)

```bash
cargo install rustfs-mcp
```

Em seguida, adicione à configuração do seu cliente MCP (Claude Desktop, Cursor, etc.):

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

Depois, pergunte ao seu assistente: **“liste meus buckets”** (ou `"list my buckets"`).

---

## 🎯 Por que escolher o RustFS MCP?

A maioria dos servidores MCP para S3 para em operações básicas de `list` / `get` / `put` / `delete`. O **RustFS MCP Server** oferece aos agentes de IA administração e operação S3 completas para produção — **482 ferramentas em 35 domínios** — em um único binário Rust seguro em memória, testado em **RustFS**, **AWS S3** e **MinIO**.

| Capacidade | Servidores MCP S3 comuns | RustFS MCP Server |
| --- | --- | --- |
| **Cobertura S3** | 5–10 ferramentas CRUD básicas (`list`, `get`, `put`, `delete`) | **482 ferramentas**: Public Access Block e status de política, Bucket Ownership Controls, Transfer Acceleration, Restauração Glacier e S3 Select, Ciclo de vida (Lifecycle), Replicação entre buckets, Object Lock (WORM e Legal Hold), Upload multipart e `upload_part_copy` no servidor, Versionamento, Criptografia (SSE-S3/KMS/DSSE), Políticas de bucket e ACLs verificadas por releitura, CORS, Notificações de eventos, Logs de acesso, Sites estáticos, Tagging, Request Payment, URLs pré-assinadas, Escritas condicionais e leituras por intervalo, Credenciais temporárias STS `assume_role`, Ferramentas da API de administração do RustFS (com `--enable-admin`) |
| **Segurança e proteções para IA** | Pouca ou nenhuma indicação para o cliente | **Anotações MCP completas** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), modo `--read-only` e lista de permissão `--allowed-buckets` no servidor, suporte a token STS temporário (`--session-token`), validação local antes de alterações, confirmação por releitura para ACLs e exclusão de replicação, e cadeia completa de erros do SDK (`{:#}`) |
| **Paridade entre backends** | Frequentemente restrito à AWS ou parsing frágil de erros | Normalizado para **RustFS**, **AWS S3** e **MinIO** — trata com clareza diferenças de cada backend (estados “não configurado” de Object Lock / Public Access Block / Ownership Controls, preservação de regras de replicação de site no RustFS, detecção de ACL não aplicada, limpeza por PUT vazio) |
| **Implantação e runtime** | Runtime Python/Node + árvore de dependências | Binário nativo único em **Rust** + arquivos de release pré-compilados (`cargo-binstall`) + imagem Docker multi-arch publicada (`linux/amd64`, `linux/arm64`), `io_uring` opcional no Linux, licença **Apache-2.0** |

---

## 📦 Instalação

### 1. Docker (Imagem pré-construída — Recomendado)

Baixe a imagem oficial multiarquitetura no Docker Hub (`linux/amd64` e `linux/arm64`):

```bash
docker pull rustfs/mcp:latest
# Ou fixe uma versão específica:
docker pull rustfs/mcp:0.9.6
```

Para permitir que o assistente envie arquivos locais (`upload_file`, `upload_part`) ou salve downloads (`get_object` no modo `download`) a partir do contêiner, monte um diretório do host:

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

### 2. Binários pré-compilados e `cargo-binstall`

Pacotes pré-compilados e `SHA256SUMS` são publicados em [GitHub Releases](https://github.com/rustfs/mcp/releases) para:

- **Linux**: `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (binários estáticos)
- **macOS**: `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Windows**: `x86_64-pc-windows-msvc`

Extraia o pacote e coloque `rustfs-mcp` (ou `rustfs-mcp.exe`) no seu `PATH`, ou instale via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo (`crates.io`)

Requer Rust 1.85+ (Rust edition 2024).

```bash
# Instalação padrão (funciona imediatamente no Linux, macOS e Windows):
cargo install rustfs-mcp

# Opcional: habilitar suporte a io-uring no Linux:
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. Compilar a partir do código-fonte

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Build release padrão (todas as plataformas)
cargo build --release -p rustfs-mcp

# Opcional: habilitar suporte a io-uring no Linux
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# Binário gerado:
./target/release/rustfs-mcp
```

### 5. Construir a imagem Docker localmente

O `Dockerfile` está na raiz do repositório:

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Build com Linux io-uring habilitado (padrão)
docker build -t rustfs/mcp .

# Ou build sem io-uring
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 Configuração de clientes MCP e guia de uso

### Caminhos de configuração dos clientes

| Cliente | Arquivo de configuração / Comando |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (global) ou `.cursor/mcp.json` (projeto) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (usa `"servers"` com `"type": "stdio"`) |
| **Claude Code** | CLI `claude mcp add` (exemplo abaixo) |

#### Claude Code (comando único via CLI)

```bash
# Usando o binário instalado
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# Ou usando a imagem Docker (sem compilação)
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

#### Passar opções via argumentos CLI (alternativa a `env`)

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

### Opções de configuração

Argumentos de linha de comando têm precedência sobre variáveis de ambiente. Execute `rustfs-mcp --help` para ver todas as opções.

| Opção CLI | Variável de ambiente | Obrigatório | Padrão | Descrição |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | Sim | — | Access Key ID S3 / AWS |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | Sim | — | Secret Access Key S3 / AWS |
| `--session-token` | `AWS_SESSION_TOKEN` | Não | — | Token de sessão temporário AWS STS / IAM opcional |
| `--region` | `AWS_REGION` | Não | `us-east-1` | Região usada para assinatura de requisições S3 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | Não | Padrão AWS S3 | URL de endpoint S3 personalizado (RustFS, MinIO, LocalStack, etc.) |
| `--force-path-style` | — | Não | `false` (ativado automaticamente em endpoints personalizados) | Força endereçamento S3 no estilo path-style |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | Não | `false` | Oculta e bloqueia todas as ferramentas de mutação (incluindo `get_object` no modo `download`); apenas chamadas de leitura, listagem e S3 Select são atendidas |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | Não | Todos os buckets | Lista de permissão de buckets separados por vírgula aplicada aos argumentos das ferramentas, destinos de replicação e saída de `list_buckets`. Com a lista configurada, `assume_role`, `admin_add_service_account` e `admin_add_user` ficam ocultas e suas chamadas são bloqueadas. |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | Não | `false` | Serve as ferramentas da API de administração do RustFS (`admin_*`) no endpoint nomeado por `--admin-endpoint-url`; exigem credenciais de administrador e ficam ocultas por padrão |
| `--log-level` | `RUST_LOG` | Não | `rustfs_mcp=info` | Filtro de log (gravado em `stderr` para manter `stdout` limpo para MCP stdio) |

### Exemplos de prompts para experimentar

- **Exploração e auditoria de segurança:** *“Liste meus buckets, verifique Public Access Block, status público de política, versionamento e criptografia em `prod-data` e mostre os 20 objetos mais recentes em `reports/2026/`.”*
- **Consultar dados diretamente (S3 Select):** *“Use o S3 Select para retornar as 10 primeiras linhas de erro (`level = 'ERROR'`) de `logs/2026-12-01.csv.gz` em `app-logs`.”*
- **Ciclo de vida e restauração de arquivos:** *“Inspecione as regras de lifecycle de `analytics-raw`, adicione uma regra para expirar objetos em `tmp/` após 7 dias e solicite uma restauração `Standard` de 7 dias para `archive/2024.parquet`.”*
- **Object Lock (conformidade WORM):** *“Crie um bucket com Object Lock chamado `audit-archive`, defina retenção padrão `GOVERNANCE` de 90 dias e verifique a retenção e o legal hold de `2026/q4.parquet`.”*
- **Replicação entre buckets:** *“Leia a configuração atual de replicação de `prod-assets` e configure uma regra para replicar objetos com a tag `tier=critical` para `dr-assets`.”*
- **Arquivos grandes e compartilhamento:** *“Liste uploads multipart em andamento em `media-uploads`, aborte os antigos e gere uma URL pré-assinada válida por 1 hora para baixar `releases/app.tar.gz`.”*

### Solução de problemas

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: Ocorre apenas ao optar por `--features io-uring` (ou ao instalar a versão legada `v0.9.1`). Informe `RUSTFLAGS="--cfg tokio_unstable"` ao compilar com `--features io-uring`, ou omita essa feature para uma compilação padrão.
- **Docker não consegue acessar `http://localhost:9000`**: Dentro do contêiner, `localhost` aponta para o próprio contêiner. Use `http://host.docker.internal:9000` no macOS/Windows ou adicione `"--network", "host"` em `args` no Linux.
- **Caminhos de arquivo com Docker**: Ao usar `upload_file`, `upload_part` ou `get_object` (`mode: "download"`), monte sua pasta local com `-v /caminho/local:/data` e informe caminhos em `/data/...`.
- **Logs de depuração**: Defina `RUST_LOG=debug` ou `--log-level debug`. Todos os logs vão para `stderr` sem corromper o fluxo JSON-RPC via `stdio`.

---

## 🛠️ Ferramentas S3 suportadas (482 ferramentas)

Cada ferramenta inclui anotações MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`) para que os clientes decidam automaticamente quando pedir confirmação. Consulte **[`docs/tools.md`](../tools.md)** para a referência completa de parâmetros, avisos e comportamento em RustFS / AWS S3 / MinIO das 482 ferramentas.

| Domínio | Qtd | Ferramentas |
| --- | :---: | --- |
| **[Gerenciamento e inspeção de buckets](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Operações e inspeção de objetos](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[Uploads multipart e montagem no servidor](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Versionamento](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM e Legal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Ciclo de vida de buckets](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Replicação entre buckets](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Extensões de Replicação e Escuta de Eventos (RustFS)](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[Controle de acesso (Políticas, Public Access Block e ACLs)](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Criptografia no servidor](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Tagging de buckets e objetos](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Notificações de eventos](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Logs de acesso do servidor](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Hospedagem de site estático](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Pagamento por requisitante](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[Transfer Acceleration](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[Controles de propriedade de bucket (Ownership Controls)](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[Credenciais temporárias (STS)](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 Vectors (buckets de vetores, índices e consultas)](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[Admin (RustFS, com --enable-admin)](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[Admin IAM (RustFS, com --enable-admin)](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[Gerenciamento de buckets (RustFS, com --enable-admin)](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[Operações de buckets (RustFS, com --enable-admin)](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[Operações admin: heal, rebalance e pools (RustFS, com --enable-admin)](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[Tiers e destinos remotos (RustFS, com --enable-admin)](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[Replicação de sites (RustFS, com --enable-admin)](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[Configuração (RustFS, com --enable-admin)](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[Chaves KMS (RustFS, com --enable-admin)](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[Diagnóstico, plugins e lotes (RustFS, com --enable-admin)](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[Administração do scanner e das operações de ILM](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[Administração de OIDC e provedores de identidade externos](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[Contas, permissões e MFA](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[Delegação de plugins e downloads ZIP de objetos](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Administração do catálogo Iceberg e S3 Tables](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ Arquitetura

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # Ponto de entrada, parsing CLI e inicialização MCP stdio
│   ├── lib.rs                     # Exportações de biblioteca e API pública
│   ├── config.rs                  # Gerenciamento de configuração, token STS e opções de proteção CLI/env
│   ├── admin_client.rs             # Cliente da API de administração do RustFS (transporte HTTPS, assinado com SigV4)
│   ├── server/                    # Camada de protocolo MCP
│   │   ├── mod.rs                 # Registro (rmcp tool_router) e 482 handlers de ferramentas
│   │   ├── guard.rs               # Aplicação em runtime de --read-only e --allowed-buckets
│   │   ├── requests.rs            # Tipos de payload de requisição (esquemas JSON)
│   │   ├── read_mode.rs           # Modo de leitura do get_object
│   │   ├── download_mode.rs       # Modo de download do get_object
│   │   ├── format_error.rs        # Formatação de erros com cadeia completa do SDK
│   │   ├── accelerate.rs          # Notas de resposta para Transfer Acceleration
│   │   ├── lifecycle.rs           # Resumos legíveis de regras de lifecycle
│   │   ├── object_lock.rs         # Notas de leitura do Object Lock
│   │   ├── ownership_controls.rs  # Notas de resposta para Bucket Ownership Controls
│   │   ├── policy_status.rs       # Notas de status público de políticas de bucket
│   │   ├── public_access_block.rs # Resumos e notas de Public Access Block
│   │   ├── replication.rs         # Resumos legíveis de regras de replicação
│   │   ├── request_payment.rs     # Notas por backend para Request Payment
│   │   ├── restore.rs             # Notas de restauração Glacier/arquivo
│   │   ├── select_content.rs      # Formatação de respostas S3 Select
│   │   └── shell_quote.rs         # Escape de shell para comandos de exemplo
│   └── s3_client/                 # Camada S3: um módulo por operação/domínio S3
│       ├── mod.rs                 # Construção do cliente (incluindo tokens STS) e reexportações
│       ├── fake_s3.rs             # Apenas testes: endpoint S3 simulado em memória
│       ├── copy_source.rs         # Construtor compartilhado do cabeçalho x-amz-copy-source (cópia e cópia de partes)
│       ├── sts.rs                 # Credenciais temporárias STS AssumeRole
│       ├── accelerate/            # Configuração de Transfer Acceleration de bucket
│       ├── acl/                   # ACLs de bucket e objeto (com verificação por releitura)
│       ├── bucket_admin/          # head_bucket, região, políticas, status de política, request payment
│       ├── cors/                  # Configuração CORS de bucket
│       ├── encryption/            # Criptografia padrão no servidor
│       ├── lifecycle/             # Regras de lifecycle tipadas e validação local
│       ├── logging/               # Logs de acesso do servidor
│       ├── multipart_uploads/     # Gestão multipart e upload_part_copy
│       ├── notification/          # Configurações de notificação de eventos
│       ├── object_lock/           # Configuração Object Lock, retenção e legal hold
│       ├── ownership_controls/    # Configuração de Bucket Ownership Controls
│       ├── public_access_block/   # Configuração de Bucket Public Access Block
│       ├── replication/           # Regras de replicação tipadas e validação local
│       ├── tagging/               # Conjuntos de tags de bucket e objeto
│       ├── versioning/            # Estado de versionamento e versões de objetos
│       ├── website/               # Configuração de site estático
│       └── …                      # Arquivos por operação (get_object, restore_object, select_object_content, …)
├── docs/
│   ├── tools.md                   # Referência completa de parâmetros das 482 ferramentas
│   └── i18n/                      # README e guias de uso multilíngues (8 idiomas)
├── Dockerfile                     # Dockerfile multi-stage na raiz (io-uring opcional)
└── Cargo.toml                     # Metadados do crate, features e config cargo-binstall
```

---

## 📄 Licença

Licenciado sob a [Apache License, Version 2.0](../../LICENSE) — consulte o arquivo [LICENSE](../../LICENSE) para o texto completo.

Copyright 2024–2026 RustFS, Inc.

**RustFS** é uma marca registrada da RustFS, Inc. Todas as demais marcas pertencem aos seus respectivos proprietários.
