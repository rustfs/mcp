// Copyright 2024 RustFS Team
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use anyhow::Result;
use clap::{Parser, ValueEnum};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tracing::info;

/// Transport used to serve the MCP protocol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum TransportMode {
    /// Serve MCP over standard input and output.
    #[default]
    Stdio,
    /// Serve stateless Streamable HTTP MCP on `/mcp` with `GET /healthz`.
    Http,
}

impl std::fmt::Display for TransportMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransportMode::Stdio => f.write_str("stdio"),
            TransportMode::Http => f.write_str("http"),
        }
    }
}

/// Default bind address for `--transport http`.
pub const fn default_http_addr() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080)
}

/// Configuration for `rustfs-mcp`.
#[derive(Parser, Clone)]
#[command(
    name = "rustfs-mcp",
    about = "RustFS MCP (Model Context Protocol) Server for S3 operations",
    version,
    long_about = r#"
RustFS MCP Server - Model Context Protocol server for S3 operations

This server provides S3 operations through the Model Context Protocol (MCP),
allowing AI assistants to interact with S3-compatible storage systems.

ENVIRONMENT VARIABLES:
  All command-line options can also be set via environment variables.
  Command-line arguments take precedence over environment variables.

EXAMPLES:
  # Using command-line arguments
  rustfs-mcp --access-key-id your_key --secret-access-key your_secret

  # Using environment variables
  export AWS_ACCESS_KEY_ID=your_key
  export AWS_SECRET_ACCESS_KEY=your_secret
  rustfs-mcp

  # Mixed usage (command-line overrides environment)
  export AWS_REGION=us-east-1
  rustfs-mcp --access-key-id mykey --secret-access-key mysecret --endpoint-url http://localhost:9000
"#
)]
pub struct Config {
    /// AWS Access Key ID
    #[arg(
        long = "access-key-id",
        env = "AWS_ACCESS_KEY_ID",
        help = "AWS Access Key ID for S3 authentication"
    )]
    pub access_key_id: Option<String>,

    /// AWS Secret Access Key
    #[arg(
        long = "secret-access-key",
        env = "AWS_SECRET_ACCESS_KEY",
        help = "AWS Secret Access Key for S3 authentication"
    )]
    pub secret_access_key: Option<String>,

    /// AWS Region
    #[arg(
        long = "region",
        env = "AWS_REGION",
        default_value = "us-east-1",
        help = "AWS region to use for S3 operations"
    )]
    pub region: String,

    /// Custom S3 endpoint URL
    #[arg(
        long = "endpoint-url",
        env = "AWS_ENDPOINT_URL",
        help = "Custom S3 endpoint URL (for RustFS, MinIO, LocalStack, etc.)"
    )]
    pub endpoint_url: Option<String>,

    /// RustFS management listener, independent of the S3 data endpoint.
    #[arg(long, env = "RUSTFS_MCP_ADMIN_ENDPOINT_URL")]
    pub admin_endpoint_url: Option<String>,

    /// Log level
    #[arg(
        long = "log-level",
        env = "RUST_LOG",
        default_value = "rustfs_mcp=info",
        help = "Tracing filter for the logs (this server's target is rustfs_mcp, e.g. rustfs_mcp=debug; the logs go to stderr)"
    )]
    pub log_level: String,

    /// Force path-style addressing
    #[arg(
        long = "force-path-style",
        help = "Force path-style S3 addressing (automatically enabled for custom endpoints)"
    )]
    pub force_path_style: bool,

    /// AWS session token for temporary (STS) credentials
    #[arg(
        long = "session-token",
        env = "AWS_SESSION_TOKEN",
        help = "AWS session token for temporary credentials (STS, IAM roles); optional"
    )]
    pub session_token: Option<String>,

    /// Read-only mode
    #[arg(
        long = "read-only",
        env = "RUSTFS_MCP_READ_ONLY",
        help = "Run in read-only mode: only the listing and reading tools are served, everything that changes the storage is refused"
    )]
    pub read_only: bool,

    /// Serve the admin API tools (server, cluster, IAM)
    #[arg(
        long = "enable-admin",
        env = "RUSTFS_MCP_ENABLE_ADMIN",
        help = "Serve the admin API tools (admin_*: server info, cluster usage, IAM, bucket quota) over --admin-endpoint-url, http:// or https://; they need admin-grade credentials and are hidden by default"
    )]
    pub enable_admin: bool,

    /// Restrict the tools to these buckets
    #[arg(
        long = "allowed-buckets",
        env = "RUSTFS_MCP_ALLOWED_BUCKETS",
        value_delimiter = ',',
        help = "Comma-separated bucket names the tools may touch (e.g. prod-data,dr-assets); every tool call naming another bucket is refused, bucket-optional admin tools require an explicit allowed bucket, and credential-management, whole-site, and cluster-wide admin tools are disabled"
    )]
    pub allowed_buckets: Vec<String>,

    /// Hide and refuse these tools by name
    #[arg(
        long = "denied-tools",
        env = "RUSTFS_MCP_DENIED_TOOLS",
        value_delimiter = ',',
        help = "Comma-separated tool names to hide from the tool list and refuse on call (e.g. admin_add_user,presigned_url); unknown names are ignored, and the list applies on top of --read-only"
    )]
    pub denied_tools: Vec<String>,

    /// MCP transport to serve
    #[arg(
        long = "transport",
        env = "RUSTFS_MCP_TRANSPORT",
        value_enum,
        default_value_t = TransportMode::Stdio,
        help = "MCP transport to serve: stdio (default) or http (stateless Streamable HTTP on /mcp with GET /healthz)"
    )]
    pub transport: TransportMode,

    /// Bind address for the HTTP transport
    #[arg(
        long = "http-addr",
        env = "RUSTFS_MCP_HTTP_ADDR",
        default_value_t = default_http_addr(),
        help = "Socket address to bind when --transport http is selected"
    )]
    pub http_addr: SocketAddr,
}

impl Config {
    /// Parse configuration from command-line arguments and environment variables.
    pub fn new() -> Self {
        Config::parse()
    }

    /// Validate required credentials are present.
    pub fn validate(&self) -> Result<()> {
        if self.access_key_id.is_none() {
            anyhow::bail!(
                "AWS Access Key ID is required. Set via --access-key-id or AWS_ACCESS_KEY_ID environment variable"
            );
        }

        if self.secret_access_key.is_none() {
            anyhow::bail!(
                "AWS Secret Access Key is required. Set via --secret-access-key or AWS_SECRET_ACCESS_KEY environment variable"
            );
        }

        Ok(())
    }

    /// Return validated AWS access key id.
    pub fn access_key_id(&self) -> &str {
        self.access_key_id
            .as_ref()
            .expect("Access key ID should be validated")
    }

    /// Return validated AWS secret access key.
    pub fn secret_access_key(&self) -> &str {
        self.secret_access_key
            .as_ref()
            .expect("Secret access key should be validated")
    }

    /// Return the normalized session token, treating blank strings as unset.
    pub fn normalized_session_token(&self) -> Option<&str> {
        self.session_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty())
    }

    /// Return the normalized bucket allowlist with whitespace trimmed, empty
    /// entries dropped, and duplicates removed while preserving order.
    pub fn normalized_allowed_buckets(&self) -> Vec<String> {
        let mut buckets = Vec::new();
        for entry in &self.allowed_buckets {
            let trimmed = entry.trim();
            if !trimmed.is_empty() && !buckets.iter().any(|existing| existing == trimmed) {
                buckets.push(trimmed.to_string());
            }
        }
        buckets
    }

    /// Return the normalized denied-tool list with whitespace trimmed, empty
    /// entries dropped, and duplicates removed while preserving order. The
    /// names keep their case: tool names are snake_case.
    pub fn normalized_denied_tools(&self) -> Vec<String> {
        let mut tools = Vec::new();
        for entry in &self.denied_tools {
            let trimmed = entry.trim();
            if !trimmed.is_empty() && !tools.iter().any(|existing| existing == trimmed) {
                tools.push(trimmed.to_string());
            }
        }
        tools
    }

    /// Log a redacted configuration summary.
    pub fn log_configuration(&self) {
        let access_key_display = self
            .access_key_id
            .as_ref()
            .map(|key| {
                let chars: Vec<char> = key.chars().collect();
                if chars.len() > 8 {
                    let prefix: String = chars[..4].iter().collect();
                    let suffix: String = chars[chars.len() - 4..].iter().collect();
                    format!("{prefix}...{suffix}")
                } else {
                    "*".repeat(chars.len())
                }
            })
            .unwrap_or_else(|| "Not set".to_string());

        let session_token_display = if self.normalized_session_token().is_some() {
            "[HIDDEN]"
        } else {
            "Not set"
        };

        let endpoint_display = self
            .endpoint_url
            .as_deref()
            .map(|url| format!("Custom endpoint: {}", redact_endpoint_url(url)))
            .unwrap_or_else(|| "Default AWS endpoints".to_string());

        let allowed_buckets = self.normalized_allowed_buckets();
        let allowed_buckets_display = if allowed_buckets.is_empty() {
            "All".to_string()
        } else {
            allowed_buckets.join(", ")
        };

        info!("Configuration:");
        info!("  AWS Region: {}", self.region);
        info!("  AWS Access Key ID: {}", access_key_display);
        info!("  AWS Secret Access Key: [HIDDEN]");
        info!("  AWS Session Token: {}", session_token_display);
        info!("  S3 Endpoint: {}", endpoint_display);
        info!("  Force Path Style: {}", self.force_path_style);
        info!("  Read-Only Mode: {}", self.read_only);
        info!(
            "  Admin API Tools: {}",
            if self.enable_admin {
                "enabled"
            } else {
                "hidden (start with --enable-admin to serve them)"
            }
        );
        info!("  Allowed Buckets: {}", allowed_buckets_display);
        let denied_tools = self.normalized_denied_tools();
        let denied_tools_display = if denied_tools.is_empty() {
            "None".to_string()
        } else {
            denied_tools.join(", ")
        };
        info!("  Denied Tools: {}", denied_tools_display);
        info!("  Transport: {}", self.transport);
        if self.transport == TransportMode::Http {
            info!("  HTTP Bind Address: {}", self.http_addr);
        }
        info!("  Log Level: {}", self.log_level);
    }
}

/// Strip userinfo from an endpoint URL before logging or formatting it.
pub(crate) fn redact_endpoint_url(endpoint: &str) -> String {
    let Ok(uri) = endpoint.parse::<http::Uri>() else {
        return "[invalid-endpoint-url]".to_string();
    };
    let Some(authority) = uri.authority() else {
        return endpoint.to_string();
    };
    let authority_str = authority.as_str();
    let Some((_, host_port)) = authority_str.rsplit_once('@') else {
        return endpoint.to_string();
    };
    let mut redacted = String::new();
    if let Some(scheme) = uri.scheme_str() {
        redacted.push_str(scheme);
        redacted.push_str("://");
    }
    redacted.push_str("[redacted]@");
    redacted.push_str(host_port);
    if let Some(path_and_query) = uri.path_and_query() {
        redacted.push_str(path_and_query.as_str());
    }
    redacted
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("access_key_id", &self.access_key_id)
            .field(
                "secret_access_key",
                &self.secret_access_key.as_ref().map(|_| "[redacted]"),
            )
            .field("region", &self.region)
            .field(
                "endpoint_url",
                &self.endpoint_url.as_deref().map(redact_endpoint_url),
            )
            .field("log_level", &self.log_level)
            .field("force_path_style", &self.force_path_style)
            .field(
                "session_token",
                &self.session_token.as_ref().map(|_| "[redacted]"),
            )
            .field("read_only", &self.read_only)
            .field(
                "admin_endpoint_url",
                &self.admin_endpoint_url.as_deref().map(redact_endpoint_url),
            )
            .field("enable_admin", &self.enable_admin)
            .field("allowed_buckets", &self.allowed_buckets)
            .field("denied_tools", &self.denied_tools)
            .field("transport", &self.transport)
            .field("http_addr", &self.http_addr)
            .finish()
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            access_key_id: None,
            secret_access_key: None,
            region: "us-east-1".to_string(),
            endpoint_url: None,
            admin_endpoint_url: None,
            log_level: "rustfs_mcp=info".to_string(),
            force_path_style: false,
            session_token: None,
            read_only: false,
            enable_admin: false,
            allowed_buckets: Vec::new(),
            denied_tools: Vec::new(),
            transport: TransportMode::Stdio,
            http_addr: default_http_addr(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_validation_success() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            ..Config::default()
        };

        assert!(config.validate().is_ok());
        assert_eq!(config.access_key_id(), "test_key");
        assert_eq!(config.secret_access_key(), "test_secret");
    }

    #[test]
    fn test_config_validation_missing_access_key() {
        let config = Config {
            access_key_id: None,
            secret_access_key: Some("test_secret".to_string()),
            ..Config::default()
        };

        let result = config.validate();
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Access Key ID"));
    }

    #[test]
    fn test_config_validation_missing_secret_key() {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: None,
            ..Config::default()
        };

        let result = config.validate();
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Secret Access Key")
        );
    }

    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert_eq!(config.region, "us-east-1");
        assert_eq!(config.log_level, "rustfs_mcp=info");
        assert!(!config.force_path_style);
        assert!(config.access_key_id.is_none());
        assert!(config.secret_access_key.is_none());
        assert!(config.endpoint_url.is_none());
        assert!(config.session_token.is_none());
        assert!(!config.read_only);
        assert!(config.allowed_buckets.is_empty());
        assert!(config.denied_tools.is_empty());
        assert_eq!(config.transport, TransportMode::Stdio);
        assert_eq!(config.http_addr, default_http_addr());
    }

    #[test]
    fn test_config_transport_defaults_and_http_parsing() {
        let default_cli = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
        ])
        .unwrap();
        assert_eq!(default_cli.transport, TransportMode::Stdio);
        assert_eq!(
            default_cli.http_addr,
            "127.0.0.1:8080".parse::<SocketAddr>().unwrap()
        );

        let http_cli = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
            "--transport",
            "http",
            "--http-addr",
            "127.0.0.1:9090",
        ])
        .unwrap();
        assert_eq!(http_cli.transport, TransportMode::Http);
        assert_eq!(
            http_cli.http_addr,
            "127.0.0.1:9090".parse::<SocketAddr>().unwrap()
        );

        let invalid = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
            "--transport",
            "sse",
        ]);
        assert!(invalid.is_err());

        let invalid_addr = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
            "--http-addr",
            "not-a-socket-addr",
        ]);
        assert!(invalid_addr.is_err());
    }

    #[test]
    fn test_config_cli_guardrails_and_session_token() {
        let config = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
            "--session-token",
            "  FwoGZXIvYXdzE...  ",
            "--read-only",
            "--allowed-buckets",
            " prod-data, , dr-assets, prod-data ",
        ])
        .unwrap();

        assert_eq!(config.normalized_session_token(), Some("FwoGZXIvYXdzE..."));
        assert!(config.read_only);
        assert_eq!(
            config.normalized_allowed_buckets(),
            vec!["prod-data".to_string(), "dr-assets".to_string()]
        );

        let blank_token = Config {
            session_token: Some("   ".to_string()),
            allowed_buckets: vec![" ".to_string(), String::new()],
            ..Config::default()
        };
        assert_eq!(blank_token.normalized_session_token(), None);
        assert!(blank_token.normalized_allowed_buckets().is_empty());
    }

    #[test]
    fn test_config_denied_tools_parsing_and_normalization() {
        let config = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
            "--denied-tools",
            " delete_object , , admin_delete_user, delete_object ",
        ])
        .unwrap();

        // Whitespace is trimmed, empty entries are dropped, duplicates are
        // removed, and the names keep their case (tool names are snake_case).
        assert_eq!(
            config.normalized_denied_tools(),
            vec!["delete_object".to_string(), "admin_delete_user".to_string()]
        );

        let blank = Config {
            denied_tools: vec![" ".to_string(), String::new()],
            ..Config::default()
        };
        assert!(blank.normalized_denied_tools().is_empty());
    }

    /// The command line arguments after the harness's `--` separator,
    /// which libtest passes through to the test process.
    fn args_after_separator() -> Vec<String> {
        let mut args = std::env::args().skip_while(|arg| arg != "--");
        args.next();
        args.collect()
    }

    /// `--denied-tools` also reads `RUSTFS_MCP_DENIED_TOOLS`, and the command
    /// line takes precedence over it. Each assertion runs in a child process
    /// that inherits the variable through its own environment: `set_var` in
    /// this shared test process would be an unsafe race against every other
    /// test reading the environment, native libraries included (the same
    /// shape the admin client's trust-store test uses). The child's own
    /// command line travels after `--`, which the harness passes through.
    #[test]
    fn test_config_denied_tools_env_variable() {
        let test_binary = std::env::current_exe().unwrap();
        for (child, passthrough_args) in [
            ("config::tests::denied_tools_env_child", Vec::<&str>::new()),
            (
                "config::tests::denied_tools_cli_wins_over_env_child",
                vec!["--denied-tools", "presigned_url"],
            ),
        ] {
            let output = std::process::Command::new(&test_binary)
                .env(
                    "RUSTFS_MCP_DENIED_TOOLS",
                    " delete_object ,, admin_delete_user, delete_object ",
                )
                .args(["--exact", child, "--"])
                .args(&passthrough_args)
                .output()
                .expect("run the env parse in a child with its own environment");
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            // The harness names its stream by capture mode, so look in both.
            let reported = format!("{stdout}{stderr}");
            assert!(
                output.status.success() && reported.contains("1 passed"),
                "{child}: {stdout}\n{stderr}"
            );
        }
    }

    /// The child of `test_config_denied_tools_env_variable`: the variable
    /// arrives through the inherited environment and no CLI list is given.
    /// The suite also runs this test standalone, where the parent set no
    /// variable and there is nothing to assert.
    #[test]
    fn denied_tools_env_child() {
        let passthrough: Vec<String> = args_after_separator();
        assert!(
            passthrough.is_empty(),
            "the parent passes no command line to this child: {passthrough:?}"
        );
        let Some(list) = std::env::var("RUSTFS_MCP_DENIED_TOOLS").ok() else {
            return;
        };
        assert_eq!(
            list, " delete_object ,, admin_delete_user, delete_object ",
            "the parent sets the variable this child parses"
        );
        let from_env = Config::try_parse_from([
            "rustfs-mcp",
            "--access-key-id",
            "AKIAEXAMPLE",
            "--secret-access-key",
            "SECRETEXAMPLE",
        ])
        .unwrap();
        assert_eq!(
            from_env.normalized_denied_tools(),
            vec!["delete_object".to_string(), "admin_delete_user".to_string()]
        );
    }

    /// The other child: the CLI list arrives after `--`, so it wins over
    /// the inherited environment variable.
    #[test]
    fn denied_tools_cli_wins_over_env_child() {
        let passthrough = args_after_separator();
        if passthrough.is_empty() {
            // The suite also runs this test standalone without the parent's
            // command line; nothing to assert there.
            return;
        }
        assert_eq!(
            passthrough,
            vec!["--denied-tools", "presigned_url"],
            "the parent passes the CLI list this child parses"
        );
        let mut argv = vec![
            "rustfs-mcp".to_string(),
            "--access-key-id".to_string(),
            "AKIAEXAMPLE".to_string(),
            "--secret-access-key".to_string(),
            "SECRETEXAMPLE".to_string(),
        ];
        argv.extend(passthrough);
        let from_cli = Config::try_parse_from(argv).unwrap();
        assert_eq!(
            from_cli.normalized_denied_tools(),
            vec!["presigned_url".to_string()]
        );
    }

    /// The default log filter names this crate's target. It used to name
    /// `rustfs_mcp_server`, a former crate name that matches nothing, so a
    /// server started without `--log-level` logged none of its own lines.
    #[test]
    fn test_default_log_filter_names_this_crate() {
        assert_eq!(Config::default().log_level, "rustfs_mcp=info");
        assert!(
            Config::default()
                .log_level
                .starts_with(concat!(env!("CARGO_CRATE_NAME"), "="))
        );

        // The command line agrees with the default unless RUST_LOG says otherwise.
        if std::env::var_os("RUST_LOG").is_none() {
            let config = Config::try_parse_from(["rustfs-mcp"]).unwrap();
            assert_eq!(config.log_level, Config::default().log_level);
        }
    }

    #[test]
    fn test_config_debug_redacts_secrets_and_endpoint_userinfo() {
        let config = Config {
            access_key_id: Some("AKIAEXAMPLE1234".to_string()),
            secret_access_key: Some("super-secret-aws-key".to_string()),
            session_token: Some("super-secret-session-token".to_string()),
            endpoint_url: Some("https://admin:topsecret@s3.example.com:9000/prefix".to_string()),
            ..Config::default()
        };
        let rendered = format!("{config:?}");
        assert!(!rendered.contains("super-secret-aws-key"), "{rendered}");
        assert!(
            !rendered.contains("super-secret-session-token"),
            "{rendered}"
        );
        assert!(!rendered.contains("topsecret"), "{rendered}");
        assert!(rendered.contains("[redacted]"), "{rendered}");
        assert!(
            rendered.contains("https://[redacted]@s3.example.com:9000/prefix"),
            "{rendered}"
        );
    }

    #[test]
    fn test_config_log_configuration_handles_multibyte_utf8_access_key() {
        let config = Config {
            access_key_id: Some("密钥一二三四五六七八九".to_string()),
            secret_access_key: Some("secret".to_string()),
            endpoint_url: Some("https://user:pass@storage.example.com:9000".to_string()),
            ..Config::default()
        };
        // Must not panic when slicing multi-byte UTF-8 access_key_id.
        config.log_configuration();
    }
}
