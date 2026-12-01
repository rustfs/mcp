[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Administração completa de armazenamento de objetos S3 para assistentes de IA — 68 ferramentas MCP em um único binário Rust</strong>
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
  <a href="../tools.md">🛠️ Referência das 68 ferramentas</a> ·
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

### Opção 2: Instalar via Cargo (`crates.io`)

```bash
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp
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

A maioria dos servidores MCP para S3 para em operações básicas de `list` / `get` / `put` / `delete`. O **RustFS MCP Server** oferece aos agentes de IA administração e operação S3 completas para produção — **68 ferramentas em 15 domínios** — em um único binário Rust seguro em memória, testado em **RustFS**, **AWS S3** e **MinIO**.

| Capacidade | Servidores MCP S3 comuns | RustFS MCP Server |
| --- | --- | --- |
| **Cobertura S3** | 5–10 ferramentas CRUD básicas (`list`, `get`, `put`, `delete`) | **68 ferramentas**: Ciclo de vida (Lifecycle), Replicação entre buckets, Object Lock (WORM e Legal Hold), Upload multipart e `upload_part_copy` no servidor, Versionamento, Criptografia (SSE-S3/KMS/DSSE), Políticas de bucket e ACLs verificadas por releitura, CORS, Notificações de eventos, Logs de acesso, Sites estáticos, Tagging, Request Payment, URLs pré-assinadas, Leituras por intervalo e condicionais |
| **Segurança para agentes de IA** | Pouca ou nenhuma indicação para o cliente | **Anotações MCP completas** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), validação local antes de alterações, confirmação por releitura para ACLs e exclusão de replicação, e cadeia completa de erros do SDK (`{:#}`) |
| **Paridade entre backends** | Frequentemente restrito à AWS ou parsing frágil de erros | Normalizado para **RustFS**, **AWS S3** e **MinIO** — trata com clareza diferenças de cada backend (estados “não configurado” do Object Lock, regras de replicação de site no RustFS, detecção de ACL não aplicada, limpeza por PUT vazio) |
| **Implantação e runtime** | Runtime Python/Node + árvore de dependências | Binário nativo único em **Rust** + imagem Docker multi-arch publicada (`linux/amd64`, `linux/arm64`), `io_uring` opcional no Linux, licença **Apache-2.0** |

---

## 📦 Instalação

### 1. Docker (Imagem pré-construída — Recomendado)

Baixe a imagem oficial multiarquitetura no Docker Hub (`linux/amd64` e `linux/arm64`):

```bash
docker pull rustfs/mcp:latest
# Ou fixe uma versão específica:
docker pull rustfs/mcp:0.9.1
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

A partir dos lançamentos gerados por esta branch, pacotes pré-compilados e `SHA256SUMS` são publicados em [GitHub Releases](https://github.com/rustfs/mcp/releases) para:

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
# Versão atual no crates.io (v0.9.1 ativa io-uring por padrão e exige tokio_unstable):
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp

# Ou instalar a v0.9.1 sem io-uring / tokio_unstable (recomendado no macOS e Windows):
cargo install rustfs-mcp --no-default-features
```

> **Nota sobre próximas versões:** Na branch `main` e nas versões posteriores à `v0.9.1`, `io-uring` é opcional (`default = []`), permitindo instalar com um simples `cargo install rustfs-mcp` em todas as plataformas. Para ativar `io_uring` no Linux: `RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring`.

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
| `--region` | `AWS_REGION` | Não | `us-east-1` | Região usada para assinatura de requisições S3 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | Não | Padrão AWS S3 | URL de endpoint S3 personalizado (RustFS, MinIO, LocalStack, etc.) |
| `--force-path-style` | — | Não | `false` (ativado automaticamente em endpoints personalizados) | Força endereçamento S3 no estilo path-style |
| `--log-level` | `RUST_LOG` | Não | `rustfs_mcp_server=info` | Filtro de log (gravado em `stderr` para manter `stdout` limpo para MCP stdio) |

### Exemplos de prompts para experimentar

- **Exploração e auditoria:** *“Liste meus buckets, verifique se versionamento e criptografia estão ativos em `prod-data` e mostre os 20 objetos mais recentes em `reports/2026/`.”*
- **Automação de ciclo de vida:** *“Inspecione as regras de lifecycle de `analytics-raw`, depois adicione uma regra para expirar objetos em `tmp/` após 7 dias e abortar uploads multipart incompletos após 3 dias.”*
- **Object Lock (conformidade WORM):** *“Crie um bucket com Object Lock chamado `audit-archive`, defina retenção padrão `GOVERNANCE` de 90 dias e verifique a retenção e o legal hold de `2026/q4.parquet`.”*
- **Replicação entre buckets:** *“Leia a configuração atual de replicação de `prod-assets` e configure uma regra para replicar objetos com a tag `tier=critical` para `dr-assets`.”*
- **Arquivos grandes e compartilhamento:** *“Liste uploads multipart em andamento em `media-uploads`, aborte os antigos e gere uma URL pré-assinada válida por 1 hora para baixar `releases/app.tar.gz`.”*

### Solução de problemas

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: Na `v0.9.1`, use `RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp` ou desative `io-uring` com `cargo install rustfs-mcp --no-default-features`.
- **Docker não consegue acessar `http://localhost:9000`**: Dentro do contêiner, `localhost` aponta para o próprio contêiner. Use `http://host.docker.internal:9000` no macOS/Windows ou adicione `"--network", "host"` em `args` no Linux.
- **Caminhos de arquivo com Docker**: Ao usar `upload_file`, `upload_part` ou `get_object` (`mode: "download"`), monte sua pasta local com `-v /caminho/local:/data` e informe caminhos em `/data/...`.
- **Logs de depuração**: Defina `RUST_LOG=debug` ou `--log-level debug`. Todos os logs vão para `stderr` sem corromper o fluxo JSON-RPC via `stdio`.

---

## 🛠️ Ferramentas S3 suportadas (68 ferramentas)

Cada ferramenta inclui anotações MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`) para que os clientes decidam automaticamente quando pedir confirmação. Consulte **[`docs/tools.md`](../tools.md)** para a referência completa de parâmetros, avisos e comportamento em RustFS / AWS S3 / MinIO das 68 ferramentas.

| Domínio | Qtd | Ferramentas |
| --- | :---: | --- |
| **[Gerenciamento e inspeção de buckets](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Operações e inspeção de objetos](../tools.md#object-operations--inspection)** | 10 | `list_objects`, `get_object`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `presigned_url`, `delete_object`, `delete_objects` |
| **[Uploads multipart e montagem no servidor](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Versionamento](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM e Legal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Ciclo de vida de buckets](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Replicação entre buckets](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Controle de acesso (Políticas e ACLs)](../tools.md#access-control-bucket-policies--acls)** | 7 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Criptografia no servidor](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Tagging de buckets e objetos](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Notificações de eventos](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Logs de acesso do servidor](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Hospedagem de site estático](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Pagamento por requisitante](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |

---

## 🏗️ Arquitetura

```text
rustfs-mcp/
├── src/
│   ├── main.rs                # Ponto de entrada, parsing CLI e inicialização MCP stdio
│   ├── lib.rs                 # Exportações de biblioteca e API pública
│   ├── config.rs              # Gerenciamento de configuração e opções CLI/env
│   ├── server/                # Camada de protocolo MCP
│   │   ├── mod.rs             # Registro (rmcp tool_router) e 68 handlers de ferramentas
│   │   ├── requests.rs        # Tipos de payload de requisição (esquemas JSON)
│   │   ├── read_mode.rs       # Modo de leitura do get_object
│   │   ├── download_mode.rs   # Modo de download do get_object
│   │   ├── format_error.rs    # Formatação de erros com cadeia completa do SDK
│   │   ├── lifecycle.rs       # Resumos legíveis de regras de lifecycle
│   │   ├── object_lock.rs     # Notas de leitura do Object Lock
│   │   ├── replication.rs     # Resumos legíveis de regras de replicação
│   │   ├── request_payment.rs # Notas por backend para Request Payment
│   │   └── shell_quote.rs     # Escape de shell para comandos de exemplo
│   └── s3_client/             # Camada S3: um módulo por operação/domínio S3
│       ├── mod.rs             # Construção do cliente e reexportações
│       ├── fake_s3.rs         # Apenas testes: endpoint S3 simulado em memória
│       ├── bucket_admin/      # head_bucket, região, políticas, request payment
│       ├── acl/               # ACLs de bucket e objeto (com verificação por releitura)
│       ├── cors/              # Configuração CORS de bucket
│       ├── encryption/        # Criptografia padrão no servidor
│       ├── lifecycle/         # Regras de lifecycle tipadas e validação local
│       ├── logging/           # Logs de acesso do servidor
│       ├── multipart_uploads/ # Gestão multipart e upload_part_copy
│       ├── notification/      # Configurações de notificação de eventos
│       ├── object_lock/       # Configuração Object Lock, retenção e legal hold
│       ├── replication/       # Regras de replicação tipadas e validação local
│       ├── tagging/           # Conjuntos de tags de bucket e objeto
│       ├── versioning/        # Estado de versionamento e versões de objetos
│       ├── website/           # Configuração de site estático
│       └── …                  # Arquivos por operação (get_object, upload_file, presigned_url, …)
├── docs/
│   ├── tools.md               # Referência completa de parâmetros das 68 ferramentas
│   └── i18n/                  # README e guias de uso multilíngues (8 idiomas)
├── Dockerfile                 # Dockerfile multi-stage na raiz (io-uring opcional)
└── Cargo.toml                 # Metadados do crate, features e config cargo-binstall
```

---

## 📄 Licença

Licenciado sob a [Apache License, Version 2.0](../../LICENSE) — consulte o arquivo [LICENSE](../../LICENSE) para o texto completo.

Copyright 2024–2026 RustFS, Inc.

**RustFS** é uma marca registrada da RustFS, Inc. Todas as demais marcas pertencem aos seus respectivos proprietários.
