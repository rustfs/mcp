[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Administration S3 complète et opérations objet pour assistants IA — 68 outils MCP dans un seul binaire Rust</strong>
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
  <a href="https://docs.rustfs.com/">📖 Documentation</a> ·
  <a href="../tools.md">🛠️ Référence des 68 outils</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 Signalements de bugs</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 Discussions</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <strong>Français</strong> ·
  <a href="./README.de.md">Deutsch</a> ·
  <a href="./README.ja.md">日本語</a> ·
  <a href="./README.ko.md">한국어</a> ·
  <a href="./README.pt.md">Português</a> ·
  <a href="./README.es.md">Español</a> ·
  <a href="./README.ar.md">العربية</a>
</p>

---

## ⚡ Démarrage rapide

### Option 1 : Sans compilation avec Docker (un seul bloc JSON à coller)

Utilisez l'image Docker multi-architecture officielle (`rustfs/mcp:latest`, compatible `linux/amd64` et `linux/arm64`) — sans chaîne d'outils Rust ni étape de compilation. Collez simplement ce bloc dans la configuration de votre client MCP (Claude Desktop, Cursor, etc.) :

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

> **Astuce endpoint local :** Sous macOS et Windows, `host.docker.internal:9000` pointe vers un serveur RustFS/MinIO exécuté sur l'hôte. Sous Linux, ajoutez `"--network", "host"` dans `args` et utilisez `http://localhost:9000`. Omettez `AWS_ENDPOINT_URL` pour vous connecter directement à AWS S3.

### Option 2 : Installer via Cargo (`crates.io`)

```bash
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp
```

Ajoutez ensuite le serveur à la configuration de votre client MCP (Claude Desktop, Cursor, etc.) :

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

Demandez ensuite à votre assistant : **« Liste mes buckets »** (ou `"list my buckets"`).

---

## 🎯 Pourquoi choisir RustFS MCP ?

La plupart des serveurs MCP S3 se limitent à des commandes basiques `list` / `get` / `put` / `delete`. **RustFS MCP Server** fournit aux agents IA une véritable surface d'administration et d'exploitation S3 en production — **68 outils répartis en 15 domaines** — dans un binaire Rust unique, sûr en mémoire et testé contre **RustFS**, **AWS S3** et **MinIO**.

| Capacité | Serveurs MCP S3 classiques | RustFS MCP Server |
| --- | --- | --- |
| **Couverture S3** | 5 à 10 opérations CRUD de base (`list`, `get`, `put`, `delete`) | **68 outils** : Cycle de vie (Lifecycle), Réplication inter-buckets, Object Lock (WORM & Legal Hold), Upload multipart et `upload_part_copy` côté serveur, Versioning, Chiffrement (SSE-S3/KMS/DSSE), Stratégies de bucket et ACL vérifiées par relecture, CORS, Notifications d'événements, Journaux d'accès, Sites statiques, Tagging, Request Payment, URL présignées, Lectures partielles et conditionnelles |
| **Sécurité pour agents IA** | Indications minimales ou absentes | **Annotations d'outils MCP complètes** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), validation locale avant mutation, vérification par relecture des ACL et suppressions de réplication, et chaîne complète d'erreurs SDK (`{:#}`) |
| **Parité multi-backends** | Souvent limité à AWS ou analyse d'erreurs fragile | Comportement normalisé sur **RustFS**, **AWS S3** et **MinIO** (états « non configuré » d'Object Lock, règles de réplication de site RustFS, détection d'ACL non appliquées, réinitialisation par PUT vide) |
| **Déploiement & Runtime** | Environnement Python/Node et arbre de dépendances | Binaire natif **Rust** unique + image Docker multi-arch publiée (`linux/amd64`, `linux/arm64`), `io_uring` Linux optionnel, licence **Apache-2.0** |

---

## 📦 Installation

### 1. Docker (Image préconstruite — Recommandé)

Téléchargez l'image officielle multi-architecture depuis Docker Hub (`linux/amd64` et `linux/arm64`) :

```bash
docker pull rustfs/mcp:latest
# Ou épinglez une version précise :
docker pull rustfs/mcp:0.9.1
```

Pour permettre à votre assistant de téléverser des fichiers locaux (`upload_file`, `upload_part`) ou d'enregistrer des téléchargements (`get_object` en mode `download`) depuis le conteneur, montez un dossier hôte :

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

### 2. Binaires précompilés & `cargo-binstall`

À partir des versions publiées depuis cette branche, les archives précompilées et `SHA256SUMS` sont disponibles sur [GitHub Releases](https://github.com/rustfs/mcp/releases) pour :

- **Linux** : `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (binaires statiques)
- **macOS** : `aarch64-apple-darwin` (Apple Silicon), `x86_64-apple-darwin` (Intel)
- **Windows** : `x86_64-pc-windows-msvc`

Extrayez l'archive et placez `rustfs-mcp` (ou `rustfs-mcp.exe`) dans votre `PATH`, ou installez via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall) :

```bash
cargo binstall rustfs-mcp
```

### 3. Cargo (`crates.io`)

Nécessite Rust 1.85+ (édition Rust 2024).

```bash
# Version actuelle sur crates.io (v0.9.1 active io-uring par défaut et requiert tokio_unstable) :
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp

# Ou installer v0.9.1 sans io-uring / tokio_unstable (recommandé sous macOS et Windows) :
cargo install rustfs-mcp --no-default-features
```

> **Note pour les prochaines versions :** Sur `main` et les versions postérieures à `v0.9.1`, `io-uring` est optionnel (`default = []`) : un simple `cargo install rustfs-mcp` fonctionne immédiatement sur toutes les plateformes. Pour activer `io_uring` sous Linux : `RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring`.

### 4. Compiler depuis les sources

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Compilation release standard (toutes plateformes)
cargo build --release -p rustfs-mcp

# Optionnel : activer le support io-uring sous Linux
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# Binaire généré :
./target/release/rustfs-mcp
```

### 5. Construire l'image Docker localement

Le `Dockerfile` se trouve à la racine du dépôt :

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# Construction avec Linux io-uring activé (par défaut)
docker build -t rustfs/mcp .

# Ou sans io-uring
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

---

## 🔌 Configuration des clients MCP et guide d'utilisation

### Emplacements de configuration des clients

| Client | Fichier de configuration / Commande |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (global) ou `.cursor/mcp.json` (projet) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (utilise la clé `"servers"` avec `"type": "stdio"`) |
| **Claude Code** | CLI `claude mcp add` (exemple ci-dessous) |

#### Claude Code (une seule commande)

```bash
# Avec le binaire installé
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# Ou avec l'image Docker (sans compilation)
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

#### Passer les options via arguments CLI (alternative à `env`)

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

### Options de configuration

Les arguments CLI priment sur les variables d'environnement. Exécutez `rustfs-mcp --help` pour afficher toutes les options.

| Option CLI | Variable d'environnement | Requis | Défaut | Description |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | Oui | — | Clé d'accès S3 / AWS (Access Key ID) |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | Oui | — | Clé secrète S3 / AWS (Secret Access Key) |
| `--region` | `AWS_REGION` | Non | `us-east-1` | Région utilisée pour la signature des requêtes S3 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | Non | AWS S3 par défaut | URL d'endpoint S3 personnalisé (RustFS, MinIO, LocalStack, etc.) |
| `--force-path-style` | — | Non | `false` (auto-activé pour les endpoints personnalisés) | Force l'adressage S3 en mode path-style |
| `--log-level` | `RUST_LOG` | Non | `rustfs_mcp_server=info` | Filtre de journaux (écrits sur `stderr` pour préserver `stdout` MCP stdio) |

### Exemples de prompts à essayer

- **Exploration et audit :** *« Liste mes buckets, vérifie si le versioning et le chiffrement sont activés sur `prod-data`, puis affiche les 20 objets les plus récents sous `reports/2026/`. »*
- **Automatisation du cycle de vie :** *« Inspecte les règles de cycle de vie de `analytics-raw`, puis ajoute une règle expirant les objets sous `tmp/` après 7 jours et abandonnant les uploads multipart incomplets après 3 jours. »*
- **Object Lock (conformité WORM) :** *« Crée un bucket `audit-archive` avec Object Lock activé, définis une rétention par défaut `GOVERNANCE` de 90 jours et vérifie la rétention ainsi que le legal hold de `2026/q4.parquet`. »*
- **Réplication inter-buckets :** *« Lis la configuration de réplication de `prod-assets` et ajoute une règle répliquant les objets tagués `tier=critical` vers `dr-assets`. »*
- **Gros fichiers et partage :** *« Liste les uploads multipart en cours dans `media-uploads`, annule ceux qui sont obsolètes et génère une URL présignée de téléchargement valable 1 heure pour `releases/app.tar.gz`. »*

### Dépannage

- **`compile_error!: feature io-uring requires cfg tokio_unstable`** : Pour `v0.9.1`, utilisez `RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp`, ou désactivez `io-uring` via `cargo install rustfs-mcp --no-default-features`.
- **Docker ne parvient pas à joindre `http://localhost:9000`** : Dans un conteneur, `localhost` désigne le conteneur lui-même. Utilisez `http://host.docker.internal:9000` sous macOS/Windows, ou ajoutez `"--network", "host"` dans `args` sous Linux.
- **Chemins de fichiers locaux avec Docker** : Pour `upload_file`, `upload_part` ou `get_object` (`mode: "download"`), montez votre dossier local dans le conteneur (ex. `-v /Users/vous/fichiers:/data`) et référencez `/data/...`.
- **Journaux de débogage** : Définissez `RUST_LOG=debug` ou `--log-level debug`. Tous les journaux sont envoyés sur `stderr` sans jamais perturber le flux JSON-RPC `stdio`.

---

## 🛠️ Outils S3 pris en charge (68 outils)

Chaque outil inclut des annotations MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`) afin que votre client sache quand demander une confirmation. Consultez **[`docs/tools.md`](../tools.md)** pour la référence complète des paramètres, avertissements et spécificités RustFS / AWS S3 / MinIO des 68 outils.

| Domaine | Nb | Outils |
| --- | :---: | --- |
| **[Gestion et inspection des buckets](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Opérations et inspection des objets](../tools.md#object-operations--inspection)** | 10 | `list_objects`, `get_object`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `presigned_url`, `delete_object`, `delete_objects` |
| **[Uploads multipart et assemblage côté serveur](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Gestion des versions (Versioning)](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM et Legal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Cycle de vie des buckets](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Réplication inter-buckets](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Contrôle d'accès (Stratégies & ACL)](../tools.md#access-control-bucket-policies--acls)** | 7 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Chiffrement côté serveur](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Balisage (Tagging) buckets & objets](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Notifications d'événements](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Journaux d'accès serveur](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Hébergement de site statique](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Paiement par le demandeur](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |

---

## 🏗️ Architecture

```text
rustfs-mcp/
├── src/
│   ├── main.rs                # Point d'entrée, analyse CLI et démarrage MCP stdio
│   ├── lib.rs                 # Exports de bibliothèque et API publique
│   ├── config.rs              # Gestion de configuration et options CLI/env
│   ├── server/                # Couche protocole MCP
│   │   ├── mod.rs             # Enregistrement (rmcp tool_router) et 68 gestionnaires d'outils
│   │   ├── requests.rs        # Types de requêtes d'outils (schémas JSON)
│   │   ├── read_mode.rs       # Mode lecture de get_object
│   │   ├── download_mode.rs   # Mode téléchargement de get_object
│   │   ├── format_error.rs    # Formatage d'erreurs avec chaîne causale SDK complète
│   │   ├── lifecycle.rs       # Résumés lisibles des règles de cycle de vie
│   │   ├── object_lock.rs     # Notes de lecture Object Lock
│   │   ├── replication.rs     # Résumés lisibles des règles de réplication
│   │   ├── request_payment.rs # Notes spécifiques aux backends pour Request Payment
│   │   └── shell_quote.rs     # Échappement shell pour commandes d'exemple
│   └── s3_client/             # Couche S3 : un module par opération/domaine S3
│       ├── mod.rs             # Construction du client et ré-exports
│       ├── fake_s3.rs         # Tests uniquement : endpoint S3 simulé en mémoire
│       ├── bucket_admin/      # head_bucket, région, stratégies, request payment
│       ├── acl/               # ACL de bucket et d'objet (vérifiées par relecture)
│       ├── cors/              # Configuration CORS
│       ├── encryption/        # Chiffrement côté serveur par défaut
│       ├── lifecycle/         # Règles de cycle de vie typées et validation locale
│       ├── logging/           # Journaux d'accès serveur
│       ├── multipart_uploads/ # Gestion multipart et upload_part_copy
│       ├── notification/      # Configurations de notifications d'événements
│       ├── object_lock/       # Configuration Object Lock, rétention et legal hold
│       ├── replication/       # Règles de réplication typées et validation locale
│       ├── tagging/           # Jeux de tags de bucket et d'objet
│       ├── versioning/        # État du versioning et versions d'objets
│       ├── website/           # Configuration de site web statique
│       └── …                  # Fichiers par opération (get_object, upload_file, presigned_url, …)
├── docs/
│   ├── tools.md               # Référence complète des paramètres des 68 outils
│   └── i18n/                  # README et guides d'utilisation multilingues (8 langues)
├── Dockerfile                 # Dockerfile multi-étapes à la racine (io-uring optionnel)
└── Cargo.toml                 # Métadonnées du crate, fonctionnalités et config cargo-binstall
```

---

## 📄 Licence

Distribué sous licence [Apache License, Version 2.0](../../LICENSE) — consultez le fichier [LICENSE](../../LICENSE) pour le texte intégral.

Copyright 2024–2026 RustFS, Inc.

**RustFS** est une marque déposée de RustFS, Inc. Toutes les autres marques appartiennent à leurs propriétaires respectifs.
