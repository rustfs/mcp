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

use std::convert::Infallible;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context as TaskContext, Poll};
use std::time::Duration;

use anyhow::{Context, Result};
use bytes::Bytes;
use http::{Method, Request, Response, StatusCode, header};
use http_body_util::{BodyExt, Full, combinators::BoxBody};
use hyper::body::{Body, Frame, Incoming, SizeHint};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::server::RustfsMcpServer;

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_BODY_TIMEOUT: Duration = Duration::from_secs(30);
const ACCEPT_ERROR_BACKOFF: Duration = Duration::from_millis(50);

const DEFAULT_ALLOWED_ORIGINS: &[&str] = &[
    "http://localhost:*",
    "https://localhost:*",
    "http://127.0.0.1:*",
    "https://127.0.0.1:*",
    "http://[::1]:*",
    "https://[::1]:*",
];

type HttpBody = BoxBody<Bytes, Infallible>;
type McpHttpService = StreamableHttpService<Arc<RustfsMcpServer>, NeverSessionManager>;

#[derive(Debug, Clone, Copy)]
struct HttpServerTimeouts {
    header_read: Duration,
    body_read: Duration,
    shutdown: Duration,
}

impl Default for HttpServerTimeouts {
    fn default() -> Self {
        Self {
            header_read: HEADER_READ_TIMEOUT,
            body_read: REQUEST_BODY_TIMEOUT,
            shutdown: SHUTDOWN_TIMEOUT,
        }
    }
}

enum TimeoutBodyError<E> {
    Inner(E),
    Timeout,
}

impl<E: std::fmt::Display> std::fmt::Display for TimeoutBodyError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TimeoutBodyError::Inner(error) => error.fmt(f),
            TimeoutBodyError::Timeout => f.write_str("request body read timed out"),
        }
    }
}

struct TimeoutBody<B> {
    inner: B,
    deadline: Pin<Box<tokio::time::Sleep>>,
    timed_out: Arc<AtomicBool>,
}

impl<B> TimeoutBody<B> {
    fn new(inner: B, timeout: Duration) -> (Self, Arc<AtomicBool>) {
        let timed_out = Arc::new(AtomicBool::new(false));
        let body = Self {
            inner,
            deadline: Box::pin(tokio::time::sleep(timeout)),
            timed_out: Arc::clone(&timed_out),
        };
        (body, timed_out)
    }
}

impl<B> Body for TimeoutBody<B>
where
    B: Body + Unpin,
    B::Error: std::fmt::Display,
{
    type Data = B::Data;
    type Error = TimeoutBodyError<B::Error>;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match Pin::new(&mut self.inner).poll_frame(cx) {
            Poll::Ready(Some(Ok(frame))) => Poll::Ready(Some(Ok(frame))),
            Poll::Ready(Some(Err(error))) => Poll::Ready(Some(Err(TimeoutBodyError::Inner(error)))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => match self.deadline.as_mut().poll(cx) {
                Poll::Ready(()) => {
                    self.timed_out.store(true, Ordering::Release);
                    Poll::Ready(Some(Err(TimeoutBodyError::Timeout)))
                }
                Poll::Pending => Poll::Pending,
            },
        }
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

/// Bind `addr` and serve stateless Streamable HTTP MCP on `/mcp` plus `GET /healthz`.
pub(crate) async fn serve_http(server: RustfsMcpServer, addr: SocketAddr) -> Result<()> {
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("Failed to bind HTTP listener on {addr}"))?;
    let local_addr = listener
        .local_addr()
        .context("Failed to read bound HTTP listener address")?;

    info!("Listening for stateless Streamable HTTP MCP on http://{local_addr}/mcp");
    info!("Health check endpoint available at http://{local_addr}/healthz");

    let shutdown = CancellationToken::new();
    let signal_token = shutdown.clone();
    tokio::spawn(async move {
        if wait_for_shutdown_signal().await {
            info!("Shutdown signal received; draining HTTP server");
            signal_token.cancel();
        } else {
            warn!(
                "No shutdown signal handler available; continuing without signal-triggered shutdown"
            );
        }
    });

    serve_http_with_listener(server, listener, shutdown, HttpServerTimeouts::default()).await
}

/// Serve stateless Streamable HTTP MCP on an existing listener until `shutdown` is cancelled.
async fn serve_http_with_listener(
    server: RustfsMcpServer,
    listener: TcpListener,
    shutdown: CancellationToken,
    timeouts: HttpServerTimeouts,
) -> Result<()> {
    // Wrap once in Arc so each stateless request only increments a refcount
    // instead of cloning the tool router and SDK clients.
    let shared_server = Arc::new(server);
    // Separate cancellation from accept shutdown so in-flight MCP requests can
    // finish during graceful drain and are only force-cancelled on timeout.
    let force_cancel = CancellationToken::new();
    let mcp_config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_origins(DEFAULT_ALLOWED_ORIGINS.iter().copied())
        .with_cancellation_token(force_cancel.clone());
    let mcp_service = Arc::new(StreamableHttpService::new(
        move || Ok(Arc::clone(&shared_server)),
        Arc::new(NeverSessionManager::default()),
        mcp_config,
    ));

    let graceful = GracefulShutdown::new();
    let mut http_builder = http1::Builder::new();
    http_builder
        .timer(TokioTimer::new())
        .header_read_timeout(timeouts.header_read)
        .keep_alive(true);

    loop {
        let stream = tokio::select! {
            _ = shutdown.cancelled() => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, _peer_addr)) => stream,
                Err(error) => {
                    warn!("Failed to accept HTTP connection: {error}");
                    tokio::select! {
                        _ = shutdown.cancelled() => break,
                        _ = tokio::time::sleep(ACCEPT_ERROR_BACKOFF) => continue,
                    }
                }
            }
        };

        let io = TokioIo::new(stream);
        let service = Arc::clone(&mcp_service);
        let body_read_timeout = timeouts.body_read;
        let conn = http_builder.serve_connection(
            io,
            service_fn(move |request: Request<Incoming>| {
                route_request(request, Arc::clone(&service), body_read_timeout)
            }),
        );
        let fut = graceful.watch(conn);

        tokio::spawn(async move {
            if let Err(error) = fut.await {
                warn!("HTTP connection error: {error}");
            }
        });
    }

    drop(listener);

    if tokio::time::timeout(timeouts.shutdown, graceful.shutdown())
        .await
        .is_err()
    {
        warn!(
            "HTTP graceful shutdown timed out after {}s; cancelling remaining MCP tasks",
            timeouts.shutdown.as_secs()
        );
        force_cancel.cancel();
    }

    Ok(())
}

async fn route_request(
    request: Request<Incoming>,
    mcp_service: Arc<McpHttpService>,
    body_read_timeout: Duration,
) -> Result<Response<HttpBody>, Infallible> {
    let response = match request.uri().path() {
        "/healthz" => handle_healthz(request.method()),
        "/mcp" if request.method() == Method::POST => {
            let (parts, body) = request.into_parts();
            let (body, timed_out) = TimeoutBody::new(body, body_read_timeout);
            let response = mcp_service.handle(Request::from_parts(parts, body)).await;
            if timed_out.load(Ordering::Acquire) {
                Response::builder()
                    .status(StatusCode::REQUEST_TIMEOUT)
                    .header(header::CONNECTION, "close")
                    .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
                    .body(Full::new(Bytes::from_static(b"Request Timeout\n")).boxed())
                    .expect("valid response")
            } else {
                response
            }
        }
        "/mcp" => mcp_service.handle(request).await,
        _ => plain_response(StatusCode::NOT_FOUND, "Not Found\n"),
    };
    Ok(response)
}

fn handle_healthz(method: &Method) -> Response<HttpBody> {
    match *method {
        Method::GET => plain_response(StatusCode::OK, "ok\n"),
        Method::HEAD => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Full::new(Bytes::new()).boxed())
            .expect("valid response"),
        _ => Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .header(header::ALLOW, "GET, HEAD")
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Full::new(Bytes::from_static(b"Method Not Allowed\n")).boxed())
            .expect("valid response"),
    }
}

fn plain_response(status: StatusCode, body: &'static str) -> Response<HttpBody> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Full::new(Bytes::from_static(body.as_bytes())).boxed())
        .expect("valid response")
}

async fn wait_for_shutdown_signal() -> bool {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        let mut sigterm = signal(SignalKind::terminate())
            .inspect_err(|error| warn!("Failed to install SIGTERM handler: {error}"))
            .ok();
        let mut sigint = signal(SignalKind::interrupt())
            .inspect_err(|error| warn!("Failed to install SIGINT handler: {error}"))
            .ok();

        loop {
            if sigint.is_none() && sigterm.is_none() {
                return false;
            }
            let received = tokio::select! {
                sig = async {
                    match sigint.as_mut() {
                        Some(signal) => signal.recv().await,
                        None => std::future::pending().await,
                    }
                } => {
                    if sig.is_none() {
                        sigint = None;
                    }
                    sig.is_some()
                }
                sig = async {
                    match sigterm.as_mut() {
                        Some(signal) => signal.recv().await,
                        None => std::future::pending().await,
                    }
                } => {
                    if sig.is_none() {
                        sigterm = None;
                    }
                    sig.is_some()
                }
            };
            if received {
                return true;
            }
        }
    }

    #[cfg(not(unix))]
    {
        match tokio::signal::ctrl_c().await {
            Ok(()) => true,
            Err(error) => {
                warn!("Failed to listen for Ctrl+C: {error}");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    const TEST_TIMEOUT: Duration = Duration::from_secs(5);

    async fn spawn_test_http_server(
        timeouts: HttpServerTimeouts,
    ) -> (
        SocketAddr,
        CancellationToken,
        tokio::task::JoinHandle<Result<()>>,
    ) {
        let config = Config {
            access_key_id: Some("test_key".to_string()),
            secret_access_key: Some("test_secret".to_string()),
            endpoint_url: Some("http://127.0.0.1:1".to_string()),
            force_path_style: true,
            ..Config::default()
        };
        let server = RustfsMcpServer::new(config).await.unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = CancellationToken::new();
        let handle = tokio::spawn(serve_http_with_listener(
            server,
            listener,
            shutdown.clone(),
            timeouts,
        ));
        (addr, shutdown, handle)
    }

    async fn send_raw_request(addr: SocketAddr, request: &str) -> String {
        tokio::time::timeout(TEST_TIMEOUT, async {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream.write_all(request.as_bytes()).await.unwrap();
            stream.flush().await.unwrap();
            let mut response = Vec::new();
            stream.read_to_end(&mut response).await.unwrap();
            String::from_utf8(response).unwrap()
        })
        .await
        .expect("HTTP request timed out")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_http_healthz_and_not_found() {
        let (addr, shutdown, handle) = spawn_test_http_server(HttpServerTimeouts::default()).await;

        let ok = send_raw_request(
            addr,
            &format!("GET /healthz HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(ok.starts_with("HTTP/1.1 200 OK\r\n"), "{ok}");
        assert!(ok.ends_with("\r\n\r\nok\n"), "{ok}");

        let head = send_raw_request(
            addr,
            &format!("HEAD /healthz HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
        assert!(head.ends_with("\r\n\r\n"), "{head}");

        let method_not_allowed = send_raw_request(
            addr,
            &format!("POST /healthz HTTP/1.1\r\nHost: {addr}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(
            method_not_allowed.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"),
            "{method_not_allowed}"
        );

        let not_found = send_raw_request(
            addr,
            &format!("GET /unknown HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(
            not_found.starts_with("HTTP/1.1 404 Not Found\r\n"),
            "{not_found}"
        );

        shutdown.cancel();
        tokio::time::timeout(TEST_TIMEOUT, handle)
            .await
            .expect("server shutdown timed out")
            .unwrap()
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_http_mcp_initialize_and_tools_list_stateless() {
        let (addr, shutdown, handle) = spawn_test_http_server(HttpServerTimeouts::default()).await;

        let init_body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test-client","version":"0.1.0"}}}"#;
        let init_request = format!(
            "POST /mcp HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Content-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n\
             {init_body}",
            init_body.len()
        );
        let init_response = send_raw_request(addr, &init_request).await;
        assert!(
            init_response.starts_with("HTTP/1.1 200 OK\r\n"),
            "{init_response}"
        );
        assert!(
            init_response.contains("rustfs-mcp-server"),
            "{init_response}"
        );
        assert!(
            !init_response
                .to_ascii_lowercase()
                .contains("mcp-session-id:"),
            "stateless server must not issue a session id: {init_response}"
        );

        let list_body = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#;
        let list_request = format!(
            "POST /mcp HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Content-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n\
             {list_body}",
            list_body.len()
        );
        let list_response = send_raw_request(addr, &list_request).await;
        assert!(
            list_response.starts_with("HTTP/1.1 200 OK\r\n"),
            "{list_response}"
        );
        assert!(
            list_response.contains("list_buckets"),
            "expected tools/list to include list_buckets"
        );

        for origin in ["http://127.0.0.1:3000", "http://[::1]:5173"] {
            let allowed_origin_request = format!(
                "POST /mcp HTTP/1.1\r\n\
                 Host: {addr}\r\n\
                 Origin: {origin}\r\n\
                 Content-Type: application/json\r\n\
                 Accept: application/json, text/event-stream\r\n\
                 Content-Length: {}\r\n\
                 Connection: close\r\n\r\n\
                 {list_body}",
                list_body.len()
            );
            let allowed_origin_response = send_raw_request(addr, &allowed_origin_request).await;
            assert!(
                allowed_origin_response.starts_with("HTTP/1.1 200 OK\r\n"),
                "expected loopback origin {origin} to succeed: {allowed_origin_response}"
            );
        }

        let get_mcp = send_raw_request(
            addr,
            &format!("GET /mcp HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(
            get_mcp.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"),
            "{get_mcp}"
        );

        let head_mcp = send_raw_request(
            addr,
            &format!("HEAD /mcp HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert!(
            head_mcp.starts_with("HTTP/1.1 405 Method Not Allowed\r\n"),
            "{head_mcp}"
        );

        let disallowed_host = send_raw_request(
            addr,
            "POST /mcp HTTP/1.1\r\nHost: evil.example\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
        )
        .await;
        assert!(
            disallowed_host.starts_with("HTTP/1.1 403 Forbidden\r\n"),
            "{disallowed_host}"
        );

        for origin in ["https://evil.example", "null"] {
            let disallowed_origin = send_raw_request(
                addr,
                &format!(
                    "POST /mcp HTTP/1.1\r\n\
                     Host: {addr}\r\n\
                     Origin: {origin}\r\n\
                     Content-Type: application/json\r\n\
                     Accept: application/json, text/event-stream\r\n\
                     Content-Length: 2\r\n\
                     Connection: close\r\n\r\n{{}}"
                ),
            )
            .await;
            assert!(
                disallowed_origin.starts_with("HTTP/1.1 403 Forbidden\r\n"),
                "expected origin {origin} to be rejected: {disallowed_origin}"
            );
        }

        shutdown.cancel();
        tokio::time::timeout(TEST_TIMEOUT, handle)
            .await
            .expect("server shutdown timed out")
            .unwrap()
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_http_header_read_timeout_closes_stalled_connection() {
        let timeouts = HttpServerTimeouts {
            header_read: Duration::from_millis(150),
            ..HttpServerTimeouts::default()
        };
        let (addr, shutdown, handle) = spawn_test_http_server(timeouts).await;

        let response = tokio::time::timeout(TEST_TIMEOUT, async {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream
                .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1")
                .await
                .unwrap();
            stream.flush().await.unwrap();
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).await.unwrap();
            buf
        })
        .await
        .expect("stalled header connection was not closed before test timeout");
        assert!(
            response.is_empty(),
            "expected abrupt close on header timeout, got {}",
            String::from_utf8_lossy(&response)
        );

        shutdown.cancel();
        tokio::time::timeout(TEST_TIMEOUT, handle)
            .await
            .expect("server shutdown timed out")
            .unwrap()
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_http_body_read_timeout_returns_408() {
        let timeouts = HttpServerTimeouts {
            body_read: Duration::from_millis(150),
            ..HttpServerTimeouts::default()
        };
        let (addr, shutdown, handle) = spawn_test_http_server(timeouts).await;

        let response = tokio::time::timeout(TEST_TIMEOUT, async {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            let partial = format!(
                "POST /mcp HTTP/1.1\r\n\
                 Host: {addr}\r\n\
                 Content-Type: application/json\r\n\
                 Accept: application/json, text/event-stream\r\n\
                 Content-Length: 100\r\n\
                 Connection: close\r\n\r\n\
                 {{"
            );
            stream.write_all(partial.as_bytes()).await.unwrap();
            stream.flush().await.unwrap();
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).await.unwrap();
            String::from_utf8(buf).unwrap()
        })
        .await
        .expect("stalled body connection did not time out before test timeout");
        assert!(
            response.starts_with("HTTP/1.1 408 Request Timeout\r\n"),
            "{response}"
        );

        shutdown.cancel();
        tokio::time::timeout(TEST_TIMEOUT, handle)
            .await
            .expect("server shutdown timed out")
            .unwrap()
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_http_graceful_shutdown_drains_in_flight_request() {
        let (addr, shutdown, handle) = spawn_test_http_server(HttpServerTimeouts::default()).await;

        let list_body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}"#;
        let headers = format!(
            "POST /mcp HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Content-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n",
            list_body.len()
        );

        let mut stream = tokio::time::timeout(TEST_TIMEOUT, TcpStream::connect(addr))
            .await
            .unwrap()
            .unwrap();
        stream.write_all(headers.as_bytes()).await.unwrap();
        stream.write_all(&list_body.as_bytes()[..1]).await.unwrap();
        stream.flush().await.unwrap();

        tokio::time::sleep(Duration::from_millis(50)).await;
        shutdown.cancel();
        tokio::time::sleep(Duration::from_millis(50)).await;

        let new_conn = TcpStream::connect(addr).await;
        assert!(
            new_conn.is_err(),
            "listener should stop accepting new connections during drain"
        );

        let response = tokio::time::timeout(TEST_TIMEOUT, async {
            stream.write_all(&list_body.as_bytes()[1..]).await.unwrap();
            stream.flush().await.unwrap();
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).await.unwrap();
            String::from_utf8(buf).unwrap()
        })
        .await
        .expect("in-flight request did not finish during graceful drain");
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
        assert!(
            response.contains("list_buckets"),
            "expected tools/list response while draining: {response}"
        );

        tokio::time::timeout(TEST_TIMEOUT, handle)
            .await
            .expect("server shutdown timed out")
            .unwrap()
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_http_shutdown_timeout_exits_cleanly() {
        let timeouts = HttpServerTimeouts {
            body_read: Duration::from_secs(30),
            shutdown: Duration::from_millis(150),
            ..HttpServerTimeouts::default()
        };
        let (addr, shutdown, handle) = spawn_test_http_server(timeouts).await;

        let mut stream = tokio::time::timeout(TEST_TIMEOUT, TcpStream::connect(addr))
            .await
            .unwrap()
            .unwrap();
        let partial = format!(
            "POST /mcp HTTP/1.1\r\n\
             Host: {addr}\r\n\
             Content-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\n\
             Content-Length: 100\r\n\
             Connection: close\r\n\r\n\
             {{"
        );
        stream.write_all(partial.as_bytes()).await.unwrap();
        stream.flush().await.unwrap();

        tokio::time::sleep(Duration::from_millis(50)).await;
        shutdown.cancel();

        tokio::time::timeout(TEST_TIMEOUT, handle)
            .await
            .expect("server did not exit after shutdown timeout")
            .unwrap()
            .unwrap();
        drop(stream);
    }
}
