<div dir="rtl">

[![RustFS](https://rustfs.com/images/rustfs-github.png)](https://rustfs.com)

# خادم RustFS MCP

<p align="center">
  <strong>إدارة متكاملة لتخزين الكائنات المتوافق مع S3 لمساعدي الذكاء الاصطناعي — 394 أداة MCP في ملف تنفيذي واحد مكتوب بلغة Rust</strong>
</p>

<p align="center" dir="ltr">
  <a href="https://github.com/rustfs/mcp/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/rustfs/mcp/actions/workflows/ci.yml/badge.svg" /></a>
  <a href="https://crates.io/crates/rustfs-mcp"><img alt="crates.io" src="https://img.shields.io/crates/v/rustfs-mcp.svg" /></a>
  <a href="https://docs.rs/rustfs-mcp"><img alt="docs.rs" src="https://docs.rs/rustfs-mcp/badge.svg" /></a>
  <a href="https://hub.docker.com/r/rustfs/mcp"><img alt="Docker Hub" src="https://img.shields.io/docker/v/rustfs/mcp?sort=semver&label=docker" /></a>
  <a href="https://github.com/rustfs/mcp/releases"><img alt="GitHub Release" src="https://img.shields.io/github/v/release/rustfs/mcp" /></a>
  <a href="../../LICENSE"><img alt="License" src="https://img.shields.io/crates/l/rustfs-mcp" /></a>
  <a href="https://crates.io/crates/rustfs-mcp"><img alt="Downloads" src="https://img.shields.io/crates/d/rustfs-mcp" /></a>
</p>

<p align="center">
  <a href="https://docs.rustfs.com/">📖 التوثيق الرسمي</a> ·
  <a href="../tools.md">🛠️ المرجع الكامل لـ 394 أداة</a> ·
  <a href="https://github.com/rustfs/mcp/issues">🐛 الإبلاغ عن الأخطاء</a> ·
  <a href="https://github.com/rustfs/rustfs/discussions">💬 النقاشات</a>
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="./README.fr.md">Français</a> ·
  <a href="./README.de.md">Deutsch</a> ·
  <a href="./README.ja.md">日本語</a> ·
  <a href="./README.ko.md">한국어</a> ·
  <a href="./README.pt.md">Português</a> ·
  <a href="./README.es.md">Español</a> ·
  <strong>العربية</strong>
</p>

---

## ⚡ البدء السريع

### الخيار 1: تشغيل فوري عبر Docker دون بناء (الصق كتلة JSON واحدة فقط)

استخدم صورة Docker الرسمية متعددة المعماريات (`rustfs/mcp:latest` التي تدعم `linux/amd64` و`linux/arm64`) — دون الحاجة إلى تثبيت Rust أو تجميع الكود. الصق هذا الإعداد في عميل MCP لديك (مثل Claude Desktop أو Cursor):

<div dir="ltr">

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

</div>

> **ملاحظة لنقطة النهاية المحلية:** على macOS وWindows يتيح العنوان `host.docker.internal:9000` الوصول إلى خادم RustFS/MinIO الذي يعمل على جهازك المضيف. أما على Linux فأضف `"--network", "host"` إلى `args` واستخدم `http://localhost:9000`. وللاتصال المباشر بخدمة AWS S3 احذف `AWS_ENDPOINT_URL`.

> **متطلبات الاتصال:** أمثلة HTTP مخصّصة لطلبات S3 العادية. راجع [متطلبات HTTPS وعناوين الاسترجاع المحلية](../../README.md) قبل استخدام واجهة الإدارة أو SSE-C أو STS أو الروابط الموقّعة مسبقًا.

### الخيار 2: التثبيت عبر Cargo (`crates.io`)

<div dir="ltr">

```bash
cargo install rustfs-mcp
```

</div>

ثم أضفه إلى ملف إعدادات عميل MCP (Claude Desktop أو Cursor وغيرهما):

<div dir="ltr">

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

</div>

بعد ذلك اطلب من مساعدك: **«اعرض قائمة الحاويات (buckets) لدي»** (أو `"list my buckets"`).

---

## 🎯 لماذا تختار RustFS MCP؟

تتوقف معظم خوادم S3 MCP عند العمليات الأساسية مثل `list` و`get` و`put` و`delete`. أما **RustFS MCP Server** فيمنح وكلاء الذكاء الاصطناعي إدارة وتشغيلًا حقيقيين لـ S3 في بيئات الإنتاج — **394 أداة موزعة على 35 مجالًا** — داخل ملف تنفيذي واحد آمن للذاكرة بلغة Rust، ومُختبَر على **RustFS** و**AWS S3** و**MinIO**.

| الميزة | خوادم S3 MCP التقليدية | خادم RustFS MCP |
| --- | --- | --- |
| **تغطية عمليات S3** | 5–10 أدوات أساسية (`list`, `get`, `put`, `delete`) | **394 أداة**: حظر الوصول العام وحالة السياسة (Public Access Block & Policy Status)، ضوابط ملكية الحاوية (Ownership Controls)، تسريع النقل (Transfer Acceleration)، استعادة Glacier وS3 Select، دورة الحياة (Lifecycle)، النسخ المتماثل بين الحاويات (Replication)، قفل الكائنات Object Lock (WORM وLegal Hold)، الرفع متعدد الأجزاء و`upload_part_copy` على الخادم، إدارة الإصدارات، التشفير (SSE-S3/KMS/DSSE)، سياسات الحاويات وقوائم ACL المُتحقَّق منها بإعادة القراءة، CORS، إشعارات الأحداث، سجلات الوصول، استضافة المواقع الثابتة، الوسوم، الدفع من قِبل الطالب، الروابط الموقَّعة مسبقًا، الكتابة الشرطية والقراءة الجزئية، بيانات اعتماد مؤقتة عبر STS `assume_role`، أدوات واجهة إدارة RustFS (يتطلب `--enable-admin`) |
| **أمان وكلاء الذكاء الاصطناعي** | تلميحات أمان محدودة أو معدومة | **تعليقات MCP التوضيحية الكاملة** (`readOnlyHint`, `destructiveHint`, `idempotentHint`)، وضع `--read-only` على الخادم وقائمة السماح `--allowed-buckets`، ودعم رمز الجلسة المؤقت STS `--session-token`، والتحقق المحلي قبل التعديل، إعادة القراءة للتحقق من ACL وحذف النسخ المتماثل، وتمرير سلسلة أسباب أخطاء SDK بالكامل (`{:#}`) |
| **التوافق عبر الخلفيات** | غالبًا مقتصر على AWS أو تحليل هش للأخطاء | سلوك موحَّد عبر **RustFS** و**AWS S3** و**MinIO** مع معالجة دقيقة للفروقات (حالات عدم تهيئة Object Lock وحظر الوصول العام وضوابط الملكية، بقاء قواعد النسخ المتماثل للموقع في RustFS، كشف قوائم ACL غير المطبَّقة، المسح عبر PUT فارغ) |
| **النشر ووقت التشغيل** | بيئة Python/Node وشجرة اعتماديات كبيرة | ملف تنفيذي أصلي واحد بلغة **Rust** + أرشيفات إصدار جاهزة (`cargo-binstall`) + صورة Docker رسمية متعددة المعماريات (`linux/amd64`, `linux/arm64`)، دعم اختياري لـ Linux `io_uring`، ورخصة **Apache-2.0** |

---

## 📦 التثبيت

### 1. Docker (صورة جاهزة — موصى بها)

اسحب الصورة الرسمية متعددة المعماريات من Docker Hub (`linux/amd64` و`linux/arm64`):

<div dir="ltr">

```bash
docker pull rustfs/mcp:latest
# أو ثبّت إصدارًا محددًا:
docker pull rustfs/mcp:0.9.6
```

</div>

لتمكين المساعد من رفع الملفات المحلية (`upload_file`, `upload_part`) أو حفظ التنزيلات محليًا (`get_object` في وضع `download`) من داخل الحاوية، اربط مجلدًا من الجهاز المضيف عبر `-v`:

<div dir="ltr">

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

</div>

### 2. الملفات التنفيذية الجاهزة و`cargo-binstall`

تُنشر الأرشيفات الجاهزة وملف التحقق `SHA256SUMS` على [GitHub Releases](https://github.com/rustfs/mcp/releases) للمنصات التالية:

- **Linux**: `x86_64-unknown-linux-musl` و`aarch64-unknown-linux-musl` (ملفات تنفيذية ساكنة)
- **macOS**: `aarch64-apple-darwin` (Apple Silicon) و`x86_64-apple-darwin` (Intel)
- **Windows**: `x86_64-pc-windows-msvc`

فك ضغط الأرشيف وضع `rustfs-mcp` (أو `rustfs-mcp.exe`) ضمن `PATH`، أو ثبّته مباشرة باستخدام [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

<div dir="ltr">

```bash
cargo binstall rustfs-mcp
```

</div>

### 3. Cargo (`crates.io`)

يتطلب Rust 1.85 أو أحدث (إصدار Rust 2024).

<div dir="ltr">

```bash
# التثبيت القياسي (يعمل مباشرة على Linux وmacOS وWindows):
cargo install rustfs-mcp

# اختياري: تفعيل دعم io-uring على Linux:
RUSTFLAGS="--cfg tokio_unstable" cargo install rustfs-mcp --features io-uring
```

### 4. البناء من الشيفرة المصدرية

<div dir="ltr">

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# بناء قياسي للإصدار النهائي (لجميع الأنظمة)
cargo build --release -p rustfs-mcp

# اختياري: تفعيل دعم io-uring على Linux
RUSTFLAGS="--cfg tokio_unstable" cargo build --release --features io-uring -p rustfs-mcp

# مسار الملف التنفيذي الناتج:
./target/release/rustfs-mcp
```

</div>

### 5. بناء صورة Docker محليًا

يقع ملف `Dockerfile` في جذر المستودع مباشرة:

<div dir="ltr">

```bash
git clone https://github.com/rustfs/mcp.git
cd mcp

# بناء مع تفعيل Linux io-uring (افتراضي)
docker build -t rustfs/mcp .

# أو بناء بدون io-uring
docker build --build-arg ENABLE_IO_URING=0 -t rustfs/mcp .
```

</div>

---

## 🔌 إعداد عملاء MCP ودليل الاستخدام

### مسارات ملفات إعداد العملاء

| العميل | ملف الإعداد / الأمر |
| --- | --- |
| **Claude Desktop (macOS)** | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| **Claude Desktop (Windows)** | `%APPDATA%\Claude\claude_desktop_config.json` |
| **Claude Desktop (Linux)** | `~/.config/Claude/claude_desktop_config.json` |
| **Cursor** | `~/.cursor/mcp.json` (عام) أو `.cursor/mcp.json` (خاص بالمشروع) |
| **Windsurf** | `~/.codeium/windsurf/mcp_config.json` |
| **VS Code (Copilot MCP)** | `.vscode/mcp.json` (يستخدم المفتاح `"servers"` مع `"type": "stdio"`) |
| **Claude Code** | أمر `claude mcp add` (انظر المثال أدناه) |

#### Claude Code (إضافة بأمر واحد)

<div dir="ltr">

```bash
# باستخدام الملف التنفيذي المثبّت
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://localhost:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- rustfs-mcp

# أو باستخدام صورة Docker (بدون بناء)
claude mcp add rustfs \
  -e AWS_ENDPOINT_URL=http://host.docker.internal:9000 \
  -e AWS_ACCESS_KEY_ID=your_access_key \
  -e AWS_SECRET_ACCESS_KEY=your_secret_key \
  -e AWS_REGION=us-east-1 \
  -- docker run --rm -i \
     -e AWS_ENDPOINT_URL -e AWS_ACCESS_KEY_ID -e AWS_SECRET_ACCESS_KEY -e AWS_REGION \
     rustfs/mcp:latest
```

</div>

#### VS Code (`.vscode/mcp.json`)

<div dir="ltr">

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

</div>

#### تمرير الخيارات كوسائط سطر أوامر (بديل لـ `env`)

<div dir="ltr">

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

</div>

### خيارات التهيئة

تأخذ وسائط سطر الأوامر أولوية على متغيرات البيئة. شغّل `rustfs-mcp --help` لاستعراض جميع الخيارات.

| خيار سطر الأوامر | متغير البيئة | إلزامي | القيمة الافتراضية | الوصف |
| --- | --- | --- | --- | --- |
| `--access-key-id` | `AWS_ACCESS_KEY_ID` | نعم | — | مفتاح الوصول S3 / AWS Access Key ID |
| `--secret-access-key` | `AWS_SECRET_ACCESS_KEY` | نعم | — | المفتاح السري S3 / AWS Secret Access Key |
| `--session-token` | `AWS_SESSION_TOKEN` | لا | — | رمز جلسة مؤقت اختياري من AWS STS / IAM |
| `--region` | `AWS_REGION` | لا | `us-east-1` | المنطقة المستخدمة لتوقيع طلبات S3 |
| `--endpoint-url` | `AWS_ENDPOINT_URL` | لا | افتراضي AWS S3 | رابط نقطة نهاية S3 مخصَّصة (RustFS، MinIO، LocalStack وغيرها) |
| `--force-path-style` | — | لا | `false` (يُفعَّل تلقائيًا لنقاط النهاية المخصَّصة) | فرض العنونة بأسلوب المسار Path-Style |
| `--read-only` | `RUSTFS_MCP_READ_ONLY` | لا | `false` | إخفاء وحظر جميع أدوات التعديل (بما في ذلك وضع `download` في `get_object`)؛ لا تُقدَّم إلا طلبات القراءة والسرد وS3 Select |
| `--allowed-buckets` | `RUSTFS_MCP_ALLOWED_BUCKETS` | لا | جميع الحاويات | قائمة سماح للحاويات مفصولة بفواصل تُطبَّق على معاملات الأدوات وجهات النسخ المتماثل ومخرجات `list_buckets`. عند ضبط القائمة، تُخفى الأدوات `assume_role` و`admin_add_service_account` و`admin_add_user` ويُمنع استدعاؤها. |
| `--admin-endpoint-url` | `RUSTFS_MCP_ADMIN_ENDPOINT_URL` | `--enable-admin` | — | RustFS Admin V5 (HTTPS) |
| `--enable-admin` | `RUSTFS_MCP_ENABLE_ADMIN` | لا | `false` | يقدّم أدوات واجهة إدارة RustFS (`admin_*`) عبر العنوان الذي يحدده `--admin-endpoint-url`؛ وتتطلب بيانات اعتماد بصفة مدير، وهي مخفية افتراضيًا |
| `--log-level` | `RUST_LOG` | لا | `rustfs_mcp=info` | مستوى السجلات (تُكتب إلى `stderr` لإبقاء `stdout` نظيفًا لبروتوكول MCP stdio) |

### أمثلة لأوامر يمكنك تجربتها مع المساعد

- **الاستكشاف وتدقيق الأمان:** *«اعرض جميع الحاويات، وتحقق من حظر الوصول العام وحالة السياسة العامة وإدارة الإصدارات والتشفير على `prod-data`، وأظهر أحدث 20 كائنًا تحت `reports/2026/`.»*
- **الاستعلام عن البيانات في مكانها (S3 Select):** *«استخدم S3 Select لإرجاع أول 10 صفوف خطأ (`level = 'ERROR'`) من `logs/2026-12-01.csv.gz` في `app-logs`.»*
- **دورة الحياة واستعادة الأرشيف:** *«افحص قواعد دورة الحياة في `analytics-raw`، وأضف قاعدة لانتهاء صلاحية الكائنات تحت `tmp/` بعد 7 أيام، واطلب استعادة `Standard` لمدة 7 أيام للملف `archive/2024.parquet`.»*
- **قفل الكائنات (الامتثال WORM):** *«أنشئ حاوية مفعّل بها Object Lock باسم `audit-archive`، واضبط احتفاظًا افتراضيًا من نوع `GOVERNANCE` لمدة 90 يومًا، وتحقق من حالة الاحتفاظ والمنع القانوني لـ `2026/q4.parquet`.»*
- **النسخ المتماثل بين الحاويات:** *«اقرأ إعدادات النسخ المتماثل الحالية للحاوية `prod-assets` وأعدّ قاعدة لنسخ الكائنات الموسومة بـ `tier=critical` إلى `dr-assets`.»*
- **الملفات الكبيرة والمشاركة:** *«اعرض عمليات الرفع متعدد الأجزاء الجارية في `media-uploads`، وألغِ العمليات القديمة العالقة، وأنشئ رابط تنزيل موقَّعًا مسبقًا صالحًا لمدة ساعة لـ `releases/app.tar.gz`.»*

### استكشاف الأخطاء وإصلاحها

- **`compile_error!: feature io-uring requires cfg tokio_unstable`**: يظهر فقط عند تفعيل `--features io-uring` صراحةً (أو تثبيت الإصدار القديم `v0.9.1`). مرِّر `RUSTFLAGS="--cfg tokio_unstable"` عند البناء باستخدام `--features io-uring`، أو احذف الخاصية في البناء القياسي.
- **تعذر وصول Docker إلى `http://localhost:9000`**: داخل الحاوية يشير `localhost` إلى الحاوية نفسها. استخدم `http://host.docker.internal:9000` على macOS/Windows، أو أضف `"--network", "host"` إلى `args` على Linux.
- **مسارات الملفات مع Docker**: عند استخدام `upload_file` أو `upload_part` أو `get_object` (`mode: "download"`) اربط مجلدك المحلي عبر `-v /path/local:/data` واستخدم المسارات داخل `/data/...`.
- **سجلات التصحيح (Debug)**: اضبط `RUST_LOG=debug` أو `--log-level debug`. تُرسَل جميع السجلات إلى `stderr` ولا تؤثر أبدًا على تدفق JSON-RPC عبر `stdio`.

---

## 🛠️ أدوات S3 المدعومة (394 أداة)

تتضمن كل أداة تعليقات أمان MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`) لمساعدة العملاء على تحديد العمليات التي تستدعي تأكيد المستخدم. للاطلاع على جميع المعلمات والتحذيرات وسلوك الخلفيات (RustFS / AWS S3 / MinIO) لكامل الأدوات الـ 394، راجع **[`docs/tools.md`](../tools.md)**.

| المجال | العدد | الأدوات |
| --- | :---: | --- |
| **[إدارة الحاويات وفحصها](../tools.md#bucket-management--inspection)** | 5 | `list_buckets`, `create_bucket`, `delete_bucket`, `head_bucket`, `get_bucket_location` |
| **[عمليات الكائنات وفحصها](../tools.md#object-operations--inspection)** | 15 | `list_objects`, `list_objects_v1`, `get_object`, `get_object_torrent`, `upload_file`, `upload_content`, `copy_object`, `head_object`, `get_object_attributes`, `restore_object`, `select_object_content`, `presigned_url`, `presigned_post`, `delete_object`, `delete_objects` |
| **[الرفع متعدد الأجزاء والتجميع على الخادم](../tools.md#multipart-uploads--server-side-assembly)** | 7 | `initiate_multipart_upload`, `upload_part`, `upload_part_copy`, `list_parts`, `list_multipart_uploads`, `complete_multipart_upload`, `abort_multipart_upload` |
| **[إدارة الإصدارات (Versioning)](../tools.md#versioning)** | 4 | `get_bucket_versioning`, `put_bucket_versioning`, `list_object_versions`, `delete_object_versions` |
| **[قفل الكائنات (WORM وLegal Hold)](../tools.md#object-lock-worm-retention--legal-hold)** | 6 | `get_bucket_lock_configuration`, `put_bucket_lock_configuration`, `get_object_retention`, `put_object_retention`, `get_object_legal_hold`, `put_object_legal_hold` |
| **[دورة حياة الحاويات](../tools.md#bucket-lifecycle)** | 3 | `get_bucket_lifecycle`, `put_bucket_lifecycle`, `delete_bucket_lifecycle` |
| **[النسخ المتماثل بين الحاويات](../tools.md#cross-bucket-replication)** | 3 | `get_bucket_replication`, `put_bucket_replication`, `delete_bucket_replication` |
| **[امتدادات النسخ المتماثل والاستماع للأحداث (RustFS)](../tools.md#replication-extensions--event-listening-rustfs)** | 5 | `get_bucket_replication_metrics`, `get_bucket_replication_reset_status`, `start_bucket_replication_reset`, `check_bucket_replication`, `listen_bucket_notifications` |
| **[التحكم بالوصول (السياسات وحظر الوصول العام وACLs)](../tools.md#access-control-bucket-policies--acls)** | 11 | `get_bucket_policy`, `put_bucket_policy`, `delete_bucket_policy`, `get_bucket_policy_status`, `get_public_access_block`, `put_public_access_block`, `delete_public_access_block`, `get_bucket_acl`, `put_bucket_acl`, `get_object_acl`, `put_object_acl` |
| **[التشفير على جانب الخادم](../tools.md#server-side-encryption)** | 3 | `get_bucket_encryption`, `put_bucket_encryption`, `delete_bucket_encryption` |
| **[وسوم الحاويات والكائنات](../tools.md#bucket--object-tagging)** | 6 | `get_bucket_tagging`, `put_bucket_tagging`, `delete_bucket_tagging`, `get_object_tagging`, `put_object_tagging`, `delete_object_tagging` |
| **[مشاركة الموارد عبر النطاقات (CORS)](../tools.md#cors)** | 3 | `get_bucket_cors`, `put_bucket_cors`, `delete_bucket_cors` |
| **[إشعارات الأحداث](../tools.md#event-notifications)** | 3 | `get_bucket_notification`, `put_bucket_notification`, `delete_bucket_notification` |
| **[سجلات وصول الخادم](../tools.md#server-access-logging)** | 3 | `get_bucket_logging`, `put_bucket_logging`, `delete_bucket_logging` |
| **[استضافة المواقع الثابتة](../tools.md#static-website-hosting)** | 3 | `get_bucket_website`, `put_bucket_website`, `delete_bucket_website` |
| **[الدفع من قِبل الطالب (Request Payment)](../tools.md#request-payment)** | 2 | `get_bucket_request_payment`, `put_bucket_request_payment` |
| **[تسريع النقل](../tools.md#transfer-acceleration)** | 2 | `get_bucket_accelerate_configuration`, `put_bucket_accelerate_configuration` |
| **[ضوابط ملكية الحاوية](../tools.md#bucket-ownership-controls)** | 3 | `get_bucket_ownership_controls`, `put_bucket_ownership_controls`, `delete_bucket_ownership_controls` |
| **[بيانات الاعتماد المؤقتة (STS)](../tools.md#temporary-credentials-sts)** | 2 | `assume_role`, `assume_role_with_web_identity` |
| **[متجهات S3 (حاويات المتجهات والفهارس والاستعلامات)](../tools.md#s3-vectors-vector-buckets-indexes--queries)** | 19 | `create_vector_bucket`, `get_vector_bucket`, `list_vector_buckets`, `delete_vector_bucket`, `get_vector_bucket_policy`, `put_vector_bucket_policy`, `delete_vector_bucket_policy`, `create_vector_index`, `get_vector_index`, `list_vector_indexes`, `delete_vector_index`, `put_vectors`, `get_vectors`, `list_vectors`, `delete_vectors`, `query_vectors`, `list_vector_resource_tags`, `tag_vector_resource`, `untag_vector_resource` |
| **[الإدارة (RustFS، يتطلب --enable-admin)](../tools.md#admin-rustfs-behind---enable-admin)** | 6 | `admin_server_info`, `admin_storage_info`, `admin_cluster_usage`, `admin_runtime_capabilities`, `admin_bucket_usage`, `admin_account_info` |
| **[إدارة IAM (RustFS، يتطلب --enable-admin)](../tools.md#admin-iam-rustfs-behind---enable-admin)** | 27 | `admin_list_users`, `admin_get_user`, `admin_add_user`, `admin_delete_user`, `admin_set_user_status`, `admin_set_user_secret_key`, `admin_set_user_policy`, `admin_list_groups`, `admin_get_group`, `admin_update_group_members`, `admin_set_group_status`, `admin_remove_group`, `admin_list_policies`, `admin_get_policy`, `admin_add_policy`, `admin_delete_policy`, `admin_add_service_account`, `admin_update_service_account`, `admin_list_service_accounts`, `admin_get_service_account`, `admin_delete_service_account`, `admin_temporary_account_info`, `admin_get_access_key`, `admin_list_access_keys_bulk`, `admin_list_builtin_policy_entities`, `admin_export_iam`, `admin_import_iam` |
| **[إدارة الحاويات (RustFS، يتطلب --enable-admin)](../tools.md#admin-bucket-management-rustfs-behind---enable-admin)** | 11 | `admin_get_bucket_quota`, `admin_set_bucket_quota`, `admin_delete_bucket_quota`, `admin_bucket_quota_stats`, `admin_quota_check`, `admin_quota_migration`, `admin_list_remote_targets`, `admin_list_notification_targets`, `admin_list_notification_arns`, `admin_list_notification_subscriptions`, `admin_list_tiers` |
| **[عمليات الحاويات (RustFS، يتطلب --enable-admin)](../tools.md#admin-bucket-operations-rustfs-behind---enable-admin)** | 22 | `admin_export_bucket_metadata`, `admin_import_bucket_metadata`, `admin_recover_orphaned_bucket`, `admin_bucket_durability`, `admin_set_bucket_durability`, `admin_delete_bucket_durability`, `admin_get_bucket_etag`, `admin_set_bucket_etag`, `admin_delete_bucket_etag`, `admin_on_demand_migrate`, `admin_on_demand_migration_status`, `admin_get_on_demand_migration`, `admin_on_demand_backfill`, `admin_on_demand_backfill_status`, `admin_delete_on_demand_migration`, `admin_integrity_readiness`, `admin_integrity_inventory`, `admin_integrity_job_create`, `admin_integrity_job_status`, `admin_integrity_job_control`, `admin_get_hourly_lifecycle`, `admin_put_hourly_lifecycle` |
| **[عمليات الإدارة: heal وإعادة التوازن والمجموعات (RustFS، يتطلب --enable-admin)](../tools.md#admin-ops--heal-rebalance--pools-rustfs-behind---enable-admin)** | 23 | `admin_heal`, `admin_background_heal_status`, `admin_heal_mrf`, `admin_heal_mrf_responsibilities`, `admin_heal_mrf_cluster_responsibilities`, `admin_heal_mrf_cluster_responsibility_detail`, `admin_heal_mrf_cluster_responsibility_action`, `admin_heal_replacement_recovery_status`, `admin_rebalance_start`, `admin_rebalance_status`, `admin_rebalance_stop`, `admin_pools_list`, `admin_pools_status`, `admin_pools_maintenance_status`, `admin_pools_maintenance_enter`, `admin_pools_maintenance_exit`, `admin_pools_config_check`, `admin_pools_preflight`, `admin_pools_decommission_status`, `admin_pools_decommission_start`, `admin_pools_decommission_cancel`, `admin_pools_decommission_clear`, `admin_pools_reload` |
| **[الطبقات والأهداف البعيدة (RustFS، يتطلب --enable-admin)](../tools.md#admin-remote-tiers--targets-rustfs-behind---enable-admin)** | 18 | `admin_add_tier`, `admin_get_tier`, `admin_edit_tier`, `admin_remove_tier`, `admin_tier_stats`, `admin_tier_deletion_check`, `admin_tier_cleanup_retry`, `admin_tier_clear`, `admin_set_remote_target`, `admin_remove_remote_target`, `admin_replication_metrics`, `admin_replication_diff`, `admin_replication_mrf`, `admin_set_notification_target`, `admin_remove_notification_target`, `admin_list_audit_targets`, `admin_set_audit_target`, `admin_remove_audit_target` |
| **[نسخ الموقع المتماثل (RustFS، يتطلب --enable-admin)](../tools.md#admin-site-replication-rustfs-behind---enable-admin)** | 12 | `admin_site_replication_info`, `admin_site_replication_status`, `admin_site_replication_metainfo`, `admin_site_replication_repair_status`, `admin_site_replication_resync`, `admin_site_replication_repair`, `admin_site_replication_add`, `admin_site_replication_edit`, `admin_site_replication_remove`, `admin_site_replication_remove_capabilities`, `admin_site_replication_state_edit`, `admin_site_replication_rotate_service_account` |
| **[إدارة التهيئة (RustFS، يتطلب --enable-admin)](../tools.md#admin-config-rustfs-behind---enable-admin)** | 11 | `admin_get_config`, `admin_get_config_kv`, `admin_set_config_kv`, `admin_delete_config_kv`, `admin_help_config_kv`, `admin_list_config_history`, `admin_clear_config_history`, `admin_restore_config_history`, `admin_set_config`, `admin_get_storage_units`, `admin_set_storage_units` |
| **[مفاتيح KMS (RustFS، يتطلب --enable-admin)](../tools.md#admin-kms-rustfs-behind---enable-admin)** | 31 | `admin_kms_status`, `admin_kms_get_config`, `admin_kms_service_status`, `admin_kms_configure`, `admin_kms_reconfigure`, `admin_kms_start`, `admin_kms_stop`, `admin_kms_reload`, `admin_kms_clear_cache`, `admin_kms_describe_key`, `admin_kms_key_status`, `admin_list_kms_keys`, `admin_get_kms_key`, `admin_kms_create_key`, `admin_kms_generate_data_key`, `admin_kms_delete_key`, `admin_kms_cancel_key_deletion`, `admin_kms_enable_key`, `admin_kms_disable_key`, `admin_kms_rotate_key`, `admin_kms_tag_key`, `admin_kms_untag_key`, `admin_kms_update_key_description`, `admin_kms_rekey_start`, `admin_kms_rekey_status`, `admin_kms_rekey_cancel`, `admin_kms_backup_status`, `admin_kms_backup_create`, `admin_kms_restore_dry_run`, `admin_kms_restore`, `admin_kms_restore_abort` |
| **[التشخيص والإضافات والوظائف الدفعية (RustFS، يتطلب --enable-admin)](../tools.md#admin-diagnostics-plugins--batch-jobs-rustfs-behind---enable-admin)** | 30 | `admin_get_cluster_snapshot`, `admin_start_batch_job`, `admin_list_batch_jobs`, `admin_get_batch_job_status`, `admin_get_batch_job_definition`, `admin_cancel_batch_job`, `admin_get_module_switches`, `admin_set_module_switches`, `admin_get_extensions_catalog`, `admin_list_extension_instances`, `admin_get_plugins_catalog`, `admin_list_plugin_instances`, `admin_add_plugin_instance`, `admin_remove_plugin_instance`, `admin_get_gateway_key_inventory`, `admin_inspect_archive`, `admin_inspect_object`, `admin_get_health_info`, `admin_get_object_data_cache`, `admin_flush_object_data_cache`, `admin_get_tls_debug`, `admin_list_tls_certificates`, `admin_publish_tls_certificate`, `admin_version_check`, `admin_top_locks`, `admin_force_unlock`, `admin_obd_info`, `admin_speedtest`, `admin_realtime_metrics`, `admin_trace` |
| **[إدارة الماسح وعمليات دورة حياة الكائنات](../tools.md#admin-scanner--ilm-operations-rustfs-behind---enable-admin)** | 16 | `admin_scanner_status`, `admin_scanner_reset_cycle_state`, `admin_scanner_reset_usage_state`, `admin_scanner_usage_recovery_intent`, `admin_ilm_expiry_status`, `admin_ilm_transition_run`, `admin_ilm_transition_job_status`, `admin_ilm_transition_job_cancel`, `admin_ilm_transition_reconcile_status`, `admin_ilm_transition_reconcile`, `admin_ilm_transition_state_reconcile_status`, `admin_ilm_transition_state_reconcile`, `admin_ilm_list_recovery_records`, `admin_ilm_get_recovery_record`, `admin_ilm_action_recovery_record`, `admin_ilm_get_recovery_export` |
| **[إدارة OIDC وموفري الهوية الخارجيين](../tools.md#admin-oidc--external-idp-rustfs-behind---enable-admin)** | 16 | `admin_list_oidc_providers`, `admin_get_oidc_config`, `admin_put_oidc_config`, `admin_delete_oidc_config`, `admin_validate_oidc_config`, `admin_list_idp_configs`, `admin_get_idp_config`, `admin_put_idp_config`, `admin_delete_idp_config`, `admin_revoke_tokens`, `admin_idp_ldap_add_service_account`, `admin_idp_ldap_list_access_keys`, `admin_idp_ldap_list_policy_entities`, `admin_idp_ldap_policy_action`, `admin_attach_builtin_policy`, `admin_detach_builtin_policy` |
| **[إدارة الحسابات والأذونات والمصادقة متعددة العوامل](../tools.md#admin-account-permissions--mfa-rustfs-behind---enable-admin)** | 6 | `admin_is_admin`, `admin_evaluate_account_permissions`, `admin_change_own_password`, `admin_get_account_mfa`, `admin_get_user_mfa`, `admin_reset_user_mfa` |
| **[تفويض المكونات الإضافية وتنزيل أرشيفات ZIP](../tools.md#admin-plugin-delegations--object-zip-downloads-rustfs-behind---enable-admin)** | 11 | `admin_create_plugin_delegation`, `admin_get_plugin_delegation`, `admin_revoke_plugin_delegation`, `admin_submit_plugin_delegation_job`, `admin_query_plugin_delegation_runs`, `admin_plugin_delegation_runs_history`, `admin_plugin_delegation_runs_page`, `admin_cancel_plugin_delegation_run`, `admin_replay_plugin_delegation_run`, `admin_create_object_zip_download`, `admin_download_object_zip` |
| **[إدارة كتالوج Iceberg وS3 Tables](../tools.md#admin-iceberg--s3-tables-rest-catalog-rustfs-behind---enable-admin)** | 46 | `admin_iceberg_get_config`, `admin_iceberg_get_warehouse`, `admin_list_table_buckets`, `admin_iceberg_create_warehouse`, `admin_iceberg_delete_warehouse`, `admin_iceberg_get_table_directory_status`, `admin_iceberg_create_catalog_backup`, `admin_iceberg_export_catalog_backup`, `admin_iceberg_import_catalog_backup`, `admin_iceberg_prepare_catalog_backup_object`, `admin_iceberg_restore_catalog_backup`, `admin_iceberg_backfill_warehouse_index`, `admin_iceberg_list_namespaces`, `admin_iceberg_create_namespace`, `admin_iceberg_get_namespace`, `admin_iceberg_update_namespace_properties`, `admin_iceberg_delete_namespace`, `admin_iceberg_list_tables`, `admin_iceberg_create_table`, `admin_iceberg_get_table`, `admin_iceberg_commit_table`, `admin_iceberg_delete_table`, `admin_iceberg_rename_table`, `admin_iceberg_register_table`, `admin_iceberg_list_views`, `admin_iceberg_create_view`, `admin_iceberg_get_view`, `admin_iceberg_delete_view`, `admin_iceberg_list_table_refs`, `admin_iceberg_put_table_ref`, `admin_iceberg_delete_table_ref`, `admin_iceberg_get_table_metadata_location`, `admin_iceberg_get_table_maintenance_config`, `admin_iceberg_put_table_maintenance_config`, `admin_iceberg_get_table_diagnostics`, `admin_iceberg_export_table_catalog`, `admin_iceberg_recover_table_catalog`, `admin_iceberg_rollback_table_catalog`, `admin_iceberg_update_table_metadata_location`, `admin_iceberg_get_external_catalog_bridge`, `admin_iceberg_put_external_catalog_bridge`, `admin_iceberg_sync_external_catalog`, `admin_iceberg_get_table_credentials`, `admin_iceberg_run_table_maintenance`, `admin_iceberg_get_table_maintenance_job`, `admin_iceberg_get_table_maintenance_scheduler` |

---

## 🏗️ البنية المعمارية

<div dir="ltr">

```text
rustfs-mcp/
├── src/
│   ├── main.rs                    # نقطة الدخول، تحليل سطر الأوامر، وتشغيل خادم MCP عبر stdio
│   ├── lib.rs                     # تصدير المكتبة وواجهة البرمجة العامة
│   ├── config.rs                  # إدارة الإعدادات ورمز STS وخيارات CLI/متغيرات البيئة لضوابط الحماية
│   ├── admin_client.rs             # عميل واجهة إدارة RustFS (نقل عبر HTTPS، موقّع بـ SigV4)
│   ├── server/                    # طبقة بروتوكول MCP
│   │   ├── mod.rs                 # تسجيل الأدوات (rmcp tool_router) ومعالجات الأدوات الـ 394
│   │   ├── guard.rs               # فرض --read-only و--allowed-buckets في وقت التشغيل
│   │   ├── requests.rs            # هياكل طلبات الأدوات (مخططات JSON)
│   │   ├── read_mode.rs           # معالجة وضع القراءة لـ get_object
│   │   ├── download_mode.rs       # معالجة وضع التنزيل لـ get_object
│   │   ├── format_error.rs        # تنسيق الأخطاء مع سلسلة أسباب SDK الكاملة
│   │   ├── accelerate.rs          # ملاحظات استجابة تسريع النقل
│   │   ├── lifecycle.rs           # ملخصات مقروءة لقواعد دورة الحياة
│   │   ├── object_lock.rs         # ملاحظات قراءة Object Lock
│   │   ├── ownership_controls.rs  # ملاحظات استجابة ضوابط ملكية الحاوية
│   │   ├── policy_status.rs       # ملاحظات حالة السياسة العامة للحاوية
│   │   ├── public_access_block.rs # ملخصات وملاحظات حظر الوصول العام
│   │   ├── replication.rs         # ملخصات مقروءة لقواعد النسخ المتماثل
│   │   ├── request_payment.rs     # ملاحظات الخلفيات لـ Request Payment
│   │   ├── restore.rs             # ملاحظات استعادة Glacier/الأرشيف
│   │   ├── select_content.rs      # تنسيق استجابة S3 Select
│   │   └── shell_quote.rs         # تنسيق أمثلة أوامر الصدفة بأمان
│   └── s3_client/                 # طبقة S3: وحدة مستقلة لكل عملية أو مجال
│       ├── mod.rs                 # إنشاء العميل (بما في ذلك رموز جلسة STS) وإعادة تصدير العمليات
│       ├── fake_s3.rs             # للاختبارات فقط: خادم S3 محاكى داخل العملية
│       ├── copy_source.rs         # باني ترويسة x-amz-copy-source المشترك (النسخ ونسخ الأجزاء)
│       ├── sts.rs                 # بيانات اعتماد مؤقتة عبر STS AssumeRole
│       ├── accelerate/            # إعدادات تسريع نقل الحاويات
│       ├── acl/                   # قوائم ACL للحاويات والكائنات (مع التحقق بإعادة القراءة)
│       ├── bucket_admin/          # head_bucket والموقع والسياسات وحالة السياسة وRequest Payment
│       ├── cors/                  # إعدادات CORS للحاويات
│       ├── encryption/            # التشفير الافتراضي على جانب الخادم
│       ├── lifecycle/             # قواعد دورة الحياة والتحقق المحلي
│       ├── logging/               # سجلات وصول الخادم
│       ├── multipart_uploads/     # إدارة الرفع متعدد الأجزاء وupload_part_copy
│       ├── notification/          # إعدادات إشعارات الأحداث
│       ├── object_lock/           # إعدادات Object Lock والاحتفاظ والمنع القانوني
│       ├── ownership_controls/    # إعدادات ضوابط ملكية الحاوية
│       ├── public_access_block/   # إعدادات حظر الوصول العام للحاوية
│       ├── replication/           # قواعد النسخ المتماثل والتحقق المحلي
│       ├── tagging/               # وسوم الحاويات والكائنات
│       ├── versioning/            # حالة إدارة الإصدارات وإصدارات الكائنات
│       ├── website/               # إعدادات المواقع الثابتة
│       └── …                      # وحدات العمليات الفردية (get_object, restore_object, select_object_content, …)
├── docs/
│   ├── tools.md                   # المرجع الكامل لمعلمات الأدوات الـ 394
│   └── i18n/                      # ملفات README وأدلة الاستخدام متعددة اللغات (8 لغات)
├── Dockerfile                     # ملف Dockerfile متعدد المراحل في الجذر (يدعم io-uring اختياريًا)
└── Cargo.toml                     # بيانات الحزمة والميزات وإعداد cargo-binstall
```

</div>

---

## 📄 الترخيص

مرخَّص بموجب [Apache License, Version 2.0](../../LICENSE) — راجع ملف [LICENSE](../../LICENSE) للاطلاع على النص الكامل.

Copyright 2024–2026 RustFS, Inc.

**RustFS** علامة تجارية مملوكة لشركة RustFS, Inc. جميع العلامات التجارية الأخرى ملك لأصحابها المعنيين.

</div>
