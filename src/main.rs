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

use anyhow::{Context, Result};
use clap::Parser;
use rustfs_mcp::{Config, run_server_with_validated_config};
use std::env;
use tracing::{Level, error, info};
use tracing_subscriber::filter::{EnvFilter, FilterExt, filter_fn};
use tracing_subscriber::prelude::*;

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::parse();

    init_tracing(&config)?;

    info!("Starting RustFS MCP Server v{}", env!("CARGO_PKG_VERSION"));

    if let Err(e) = config.validate() {
        error!("Configuration validation failed: {}", e);
        print_usage_help();
        std::process::exit(1);
    }

    config.log_configuration();

    if let Err(e) = run_server_with_validated_config(config).await {
        error!("Server error: {}", e);
        std::process::exit(1);
    }

    info!("RustFS MCP Server shutdown complete");
    Ok(())
}

fn init_tracing(config: &Config) -> Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(&config.log_level))
        .context("Failed to create log filter")?;

    // RMCP's protocol diagnostics can print tool payloads and parameter errors
    // containing input values. Keep them private even with a global debug filter.
    let subscriber = tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .with_target(false)
            .with_thread_ids(false)
            .with_thread_names(false)
            .with_writer(std::io::stderr)
            .with_filter(filter.and(private_protocol_filter())),
    );

    tracing::subscriber::set_global_default(subscriber)
        .context("Failed to set global tracing subscriber")?;

    Ok(())
}

fn private_protocol_filter() -> impl tracing_subscriber::layer::Filter<tracing_subscriber::Registry>
{
    filter_fn(|metadata| match (metadata.target(), *metadata.level()) {
        ("rmcp::service", Level::DEBUG | Level::TRACE) => false,
        (target, Level::DEBUG | Level::TRACE)
            if target == "rmcp::transport" || target.starts_with("rmcp::transport::") =>
        {
            false
        }
        ("rmcp::service", Level::WARN) => {
            let fields = metadata.fields();
            !(fields.field("id").is_some() && fields.field("error").is_some())
        }
        _ => true,
    })
}

fn print_usage_help() {
    eprintln!();
    eprintln!("RustFS MCP Server - Model Context Protocol server for S3 operations");
    eprintln!();
    eprintln!("For more help, run: rustfs-mcp --help");
    eprintln!();
    eprintln!("QUICK START:");
    eprintln!("  # Using command-line arguments");
    eprintln!("  rustfs-mcp --access-key-id YOUR_KEY --secret-access-key YOUR_SECRET");
    eprintln!();
    eprintln!("  # Using environment variables");
    eprintln!("  export AWS_ACCESS_KEY_ID=YOUR_KEY");
    eprintln!("  export AWS_SECRET_ACCESS_KEY=YOUR_SECRET");
    eprintln!("  rustfs-mcp");
    eprintln!();
    eprintln!("  # For local development with RustFS");
    eprintln!(
        "  rustfs-mcp --access-key-id minioadmin --secret-access-key minioadmin --endpoint-url http://localhost:9000"
    );
    eprintln!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::Layer;

    struct CaptureLayer(Arc<Mutex<Vec<String>>>);

    impl<S: tracing::Subscriber> Layer<S> for CaptureLayer {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _ctx: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut visitor = MessageVisitor::default();
            event.record(&mut visitor);
            self.0.lock().unwrap().push(visitor.message);
        }
    }

    #[derive(Default)]
    struct MessageVisitor {
        message: String,
    }

    impl tracing::field::Visit for MessageVisitor {
        fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
            if field.name() == "message" {
                self.message = value.to_string();
            }
        }

        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                self.message = format!("{value:?}");
            }
        }
    }

    #[test]
    fn test_private_protocol_filter_blocks_rmcp_http_transport_debug_and_trace() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry()
            .with(CaptureLayer(Arc::clone(&captured)).with_filter(private_protocol_filter()));

        tracing::subscriber::with_default(subscriber, || {
            tracing::trace!(
                target: "rmcp::transport::streamable_http_server",
                "hidden-http-trace"
            );
            tracing::debug!(
                target: "rmcp::transport::streamable_http_server",
                "hidden-http-debug"
            );
            tracing::trace!(
                target: "rmcp::transport::streamable_http_server::tower",
                "hidden-http-tower-trace"
            );
            tracing::debug!(
                target: "rmcp::transport::streamable_http_server::session::local",
                "hidden-http-session-debug"
            );
            tracing::debug!(target: "rmcp::transport::async_rw", "hidden-stdio-debug");
            tracing::trace!(target: "rmcp::service", "hidden-service-trace");
            tracing::warn!(
                target: "rmcp::transport::streamable_http_server",
                "visible-http-warn"
            );
            tracing::debug!(target: "rustfs_mcp", "visible-server-debug");
        });

        let messages = captured.lock().unwrap().clone();
        assert_eq!(messages, vec!["visible-http-warn", "visible-server-debug"]);
    }
}
