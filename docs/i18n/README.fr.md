[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# RustFS MCP Server

<p align="center">
  <strong>Administration S3 complète et opérations objet pour assistants IA — 482 outils MCP dans un seul binaire Rust</strong>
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
  <a href="../tools.md">🛠️ Référence des 482 outils</a> ·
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

> **Exigences de connexion :** Les exemples HTTP concernent les requêtes S3 ordinaires. Consultez les [exigences HTTPS et d’adresse IP de bouclage](../../README.md) avant d’utiliser l’API d’administration, SSE-C, STS ou les URL présignées.

### Option 2 : Installer via Cargo (`crates.io`)

```bash
cargo install rustfs-mcp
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

La plupart des serveurs MCP S3 se limitent à des commandes basiques `list` / `get` / `put` / `delete`. **RustFS MCP Server** fournit aux agents IA une véritable surface d'administration et d'exploitation S3 en production — **482 outils répartis en 35 domaines** — dans un binaire Rust unique, sûr en mémoire et testé contre **RustFS**, **AWS S3** et **MinIO**.

| Capacité | Serveurs MCP S3 classiques | RustFS MCP Server |
| --- | --- | --- |
| **Couverture S3** | 5 à 10 opérations CRUD de base (`list`, `get`, `put`, `delete`) | **482 outils** : Public Access Block et statut de stratégie, Bucket Ownership Controls, Transfer Acceleration, Restauration Glacier et S3 Select, Cycle de vie (Lifecycle), Réplication inter-buckets, Object Lock (WORM & Legal Hold), Upload multipart et `upload_part_copy` côté serveur, Versioning, Chiffrement (SSE-S3/KMS/DSSE), Stratégies de bucket et ACL vérifiées par relecture, CORS, Notifications d'événements, Journaux d'accès, Sites statiques, Tagging, Request Payment, URL présignées, Écritures conditionnelles et lectures partielles, Identifiants temporaires STS `assume_role`, Outils de l'API d'administration RustFS (avec `--enable-admin`) |
| **Sécurité et garde-fous IA** | Indications minimales ou absentes | **Annotations d'outils MCP complètes** (`readOnlyHint`, `destructiveHint`, `idempotentHint`), mode `--read-only` et liste blanche `--allowed-buckets` côté serveur, prise en charge des jetons STS temporaires (`--session-token`), validation locale avant mutation, vérification par relecture des ACL et suppressions de réplication, et chaîne complète d'erreurs SDK (`{:#}`) |
| **Parité multi-backends** | Souvent limité à AWS ou analyse d'erreurs fragile | Comportement normalisé sur **RustFS**, **AWS S3** et **MinIO** — gère proprement les spécificités de chaque backend (états « non configuré » d'Object Lock / Public Access Block / Ownership Controls, conservation des règles de réplication de site RustFS, détection d'ACL non appliquées, réinitialisation par PUT vide) |
| **Déploiement & Runtime** | Environnement Python/Node et arbre de dépendances | Binaire natif **Rust** unique + archives précompilées (`cargo-binstall`) + image Docker multi-arch publiée (`linux/amd64`, `linux/arm64`), `io_uring` Linux optionnel, licence **Apache-2.0** |

---

## 📦 Installation

### 1. Docker (Image préconstruite — Recommandé)

Téléchargez l'image officielle multi-architecture depuis Docker Hub (`linux/amd64` et `linux/arm64`) :

```bash
docker pull rustfs/mcp:latest
# Ou épinglez une version précise :
docker pull rustfs/mcp:0.9.6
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

Les archives précompilées et `SHA256SUMS` sont publiées sur [GitHub Releases](https://github.com/rustfs/mcp/releases) pour :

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
# Installation standard (fonctionne immédiatement sous Linux, macOS et Windows) :
cargo install rustfs-mcp

# Optionnel : activer le support io-uring sous Linux :
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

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
        "--read-only",
        "--allowed-buckets", "prod-data,dr-assets",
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
| `--session-token` | `AWS_SESSION_TOKEN` | Non | — | Jeton de session temporaire AWS STS / IAM optionnel |
| `--region` | `AWS_REGION` | Non | `us-east-1` | Région utilisée pour la signature des requêtes S3 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | Non | AWS S3 par défaut | URL d'endpoint S3 personnalisé (RustFS, MinIO, LocalStack, etc.) |
| `--force-path-style` | — | Non | `false` (auto-activé pour les endpoints personnalisés) | Force l'adressage S3 en mode path-style |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | Non | `false` | Masque et bloque tous les outils de mutation (y compris `get_object` en mode `download`) ; seuls les appels de lecture, listage et S3 Select sont servis |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | Non | Tous les buckets | Liste blanche de buckets séparés par des virgules appliquée aux arguments d'outils, aux destinations de réplication et à la sortie de `list_buckets`. Lorsqu’une liste est définie, `assume_role`, `admin_add_service_account` et `admin_add_user` sont masqués et leurs appels sont bloqués. |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | Non | `false` | Sert les outils de l'API d'administration RustFS (`admin_*`) sur l'écoute nommée par `--admin-endpoint-url` ; ils exigent des identifiants d'administration et sont masqués par défaut |
| `--log-level` | `RUST_LOG` | Non | `rustfs_mcp=info` | Filtre de journaux (écrits sur `stderr` pour préserver `stdout` MCP stdio) |

### Exemples de prompts à essayer

- **Exploration et audit de sécurité :** *« Liste mes buckets, vérifie Public Access Block, le statut public de la stratégie, le versioning et le chiffrement sur `prod-data`, puis affiche les 20 objets les plus récents sous `reports/2026/`. »*
- **Interroger les données sur place (S3 Select) :** *« Utilise S3 Select pour renvoyer les 10 premières lignes d'erreur (`level = 'ERROR'`) depuis `logs/2026-12-01.csv.gz` dans `app-logs`. »*
- **Cycle de vie et restauration d'archives :** *« Inspecte les règles de cycle de vie de `analytics-raw`, ajoute une règle expirant les objets sous `tmp/` après 7 jours et demande une restauration `Standard` de 7 jours pour `archive/2024.parquet`. »*
- **Object Lock (conformité WORM) :** *« Crée un bucket `audit-archive` avec Object Lock activé, définis une rétention par défaut `GOVERNANCE` de 90 jours et vérifie la rétention ainsi que le legal hold de `2026/q4.parquet`. »*
- **Réplication inter-buckets :** *« Lis la configuration de réplication de `prod-assets` et ajoute une règle répliquant les objets tagués `tier=critical` vers `dr-assets`. »*
- **Gros fichiers et partage :** *« Liste les uploads multipart en cours dans `media-uploads`, annule ceux qui sont obsolètes et génère une URL présignée de téléchargement valable 1 heure pour `releases/app.tar.gz`. »*

### Dépannage

- **`compile_error!: feature io-uring requires cfg tokio_unstable`** : Se produit uniquement lorsque vous activez `--features io-uring` (ou installez l'ancienne `v0.9.1`). Passez `RUSTFLAGS="--cfg tokio_unstable"` lors de la compilation avec `--features io-uring`, ou omettez cette fonctionnalité pour une compilation standard.
- **Docker ne parvient pas à joindre `http://localhost:9000`** : Dans un conteneur, `localhost` désigne le conteneur lui-même. Utilisez `http://host.docker.internal:9000` sous macOS/Windows, ou ajoutez `"--network", "host"` dans `args` sous Linux.
- **Chemins de fichiers locaux avec Docker** : Pour `upload_file`, `upload_part` ou `get_object` (`mode: "download"`), montez votre dossier local dans le conteneur (ex. `-v /Users/vous/fichiers:/data`) et référencez `/data/...`.
- **Journaux de débogage** : Définissez `RUST_LOG=debug` ou `--log-level debug`. Tous les journaux sont envoyés sur `stderr` sans jamais perturber le flux JSON-RPC `stdio`.

---

## 🛠️ Outils S3 pris en charge (482 outils)

Chaque outil inclut des annotations MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`) afin que votre client sache quand demander une confirmation. Consultez **[`docs/tools.md`](../tools.md)** pour la référence complète des paramètres, avertissements et spécificités RustFS / AWS S3 / MinIO des 482 outils.

| Domaine | Nb | Outils |
| --- | :---: | --- |
| **[Gestion et inspection des buckets](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[Opérations et inspection des objets](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[Uploads multipart et assemblage côté serveur](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[Gestion des versions (Versioning)](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[Object Lock (WORM et Legal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[Cycle de vie des buckets](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[Réplication inter-buckets](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[Extensions de réplication et écoute d'événements (RustFS)](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[Contrôle d'accès (Stratégies, Public Access Block & ACL)](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[Chiffrement côté serveur](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[Balisage (Tagging) buckets & objets](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[CORS](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[Notifications d'événements](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[Journaux d'accès serveur](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[Hébergement de site statique](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[Paiement par le demandeur](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[Accélération de transfert (Transfer Acceleration)](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[Contrôles de propriété de bucket (Ownership Controls)](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[Identifiants temporaires (STS)](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[S3 Vectors (buckets de vecteurs, index et requêtes)](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[Admin (RustFS, avec --enable-admin)](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[Admin IAM (RustFS, avec --enable-admin)](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[Administration des buckets (RustFS, avec --enable-admin)](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[Opérations de buckets (RustFS, avec --enable-admin)](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[Opérations admin : heal, rééquilibrage et pools (RustFS, avec --enable-admin)](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[Tiers et cibles distants (RustFS, avec --enable-admin)](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[Réplication de sites (RustFS, avec --enable-admin)](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[Configuration (RustFS, avec --enable-admin)](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[Clés KMS (RustFS, avec --enable-admin)](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[Diagnostics, plugins et lots (RustFS, avec --enable-admin)](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[Administration du scanner et des opérations ILM](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[Administration OIDC et fournisseurs d’identité externes](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[Comptes, autorisations et MFA](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[Délégation des extensions et téléchargements ZIP d’objets](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[Administration du catalogue Iceberg et S3 Tables](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ Architecture

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # Point d'entrée, analyse CLI et démarrage MCP stdio
│   ├── lib.rs                     # Exports de bibliothèque et API publique
│   ├── config.rs                  # Gestion de configuration, jeton STS et options garde-fous CLI/env
│   ├── admin_client.rs             # Client de l'API d'administration RustFS (transport HTTPS, signature SigV4)
│   ├── server/                    # Couche protocole MCP
│   │   ├── mod.rs                 # Enregistrement (rmcp tool_router) et 482 gestionnaires d'outils
│   │   ├── guard.rs               # Application à l'exécution de --read-only et --allowed-buckets
│   │   ├── requests.rs            # Types de requêtes d'outils (schémas JSON)
│   │   ├── read_mode.rs           # Mode lecture de get_object
│   │   ├── download_mode.rs       # Mode téléchargement de get_object
│   │   ├── format_error.rs        # Formatage d'erreurs avec chaîne causale SDK complète
│   │   ├── accelerate.rs          # Notes de réponse pour Transfer Acceleration
│   │   ├── lifecycle.rs           # Résumés lisibles des règles de cycle de vie
│   │   ├── object_lock.rs         # Notes de lecture Object Lock
│   │   ├── ownership_controls.rs  # Notes de réponse pour Bucket Ownership Controls
│   │   ├── policy_status.rs       # Notes sur le statut public des stratégies de bucket
│   │   ├── public_access_block.rs # Résumés et notes Public Access Block
│   │   ├── replication.rs         # Résumés lisibles des règles de réplication
│   │   ├── request_payment.rs     # Notes spécifiques aux backends pour Request Payment
│   │   ├── restore.rs             # Notes de restauration Glacier/archives
│   │   ├── select_content.rs      # Formatage des réponses S3 Select
│   │   └── shell_quote.rs         # Échappement shell pour commandes d'exemple
│   └── s3_client/                 # Couche S3 : un module par opération/domaine S3
│       ├── mod.rs                 # Construction du client (jetons STS inclus) et ré-exports
│       ├── fake_s3.rs             # Tests uniquement : endpoint S3 simulé en mémoire
│       ├── copy_source.rs         # Constructeur partagé de l'en-tête x-amz-copy-source (copie et copie de parties)
│       ├── sts.rs                 # Identifiants temporaires STS AssumeRole
│       ├── accelerate/            # Configuration Transfer Acceleration de bucket
│       ├── acl/                   # ACL de bucket et d'objet (vérifiées par relecture)
│       ├── bucket_admin/          # head_bucket, région, stratégies, statut de stratégie, request payment
│       ├── cors/                  # Configuration CORS
│       ├── encryption/            # Chiffrement côté serveur par défaut
│       ├── lifecycle/             # Règles de cycle de vie typées et validation locale
│       ├── logging/               # Journaux d'accès serveur
│       ├── multipart_uploads/     # Gestion multipart et upload_part_copy
│       ├── notification/          # Configurations de notifications d'événements
│       ├── object_lock/           # Configuration Object Lock, rétention et legal hold
│       ├── ownership_controls/    # Configuration Bucket Ownership Controls
│       ├── public_access_block/   # Configuration Bucket Public Access Block
│       ├── replication/           # Règles de réplication typées et validation locale
│       ├── tagging/               # Jeux de tags de bucket et d'objet
│       ├── versioning/            # État du versioning et versions d'objets
│       ├── website/               # Configuration de site web statique
│       └── …                      # Fichiers par opération (get_object, restore_object, select_object_content, …)
├── docs/
│   ├── tools.md                   # Référence complète des paramètres des 482 outils
│   └── i18n/                      # README et guides d'utilisation multilingues (8 langues)
├── Dockerfile                     # Dockerfile multi-étapes à la racine (io-uring optionnel)
└── Cargo.toml                     # Métadonnées du crate, fonctionnalités et config cargo-binstall
```

---

## 📄 Licence

Distribué sous licence [Apache License, Version 2.0](../../LICENSE) — consultez le fichier [LICENSE](../../LICENSE) pour le texte intégral.

Copyright 2024–2026 RustFS, Inc.

**RustFS** est une marque déposée de RustFS, Inc. Toutes les autres marques appartiennent à leurs propriétaires respectifs.
