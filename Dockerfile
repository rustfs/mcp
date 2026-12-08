# Copyright 2024 RustFS Team
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.

FROM rust:1.100.0-bookworm AS builder

WORKDIR /build

ARG ENABLE_IO_URING=1

# Copy project and build a reproducible release binary.
COPY . .
RUN if [ "$ENABLE_IO_URING" = "1" ]; then \
      RUSTFLAGS="--cfg tokio_unstable" cargo build --release --locked --features io-uring -p rustfs-mcp; \
    else \
      cargo build --release --locked --no-default-features -p rustfs-mcp; \
    fi

FROM debian:bookworm-slim AS runtime

ARG VERSION=dev

LABEL org.opencontainers.image.title="RustFS MCP Server" \
      org.opencontainers.image.description="High-performance Model Context Protocol (MCP) server exposing 342 S3-compatible object storage and RustFS admin tools for AI assistants." \
      org.opencontainers.image.url="https://rustfs.com" \
      org.opencontainers.image.source="https://github.com/rustfs/mcp" \
      org.opencontainers.image.documentation="https://github.com/rustfs/mcp#readme" \
      org.opencontainers.image.licenses="Apache-2.0" \
      org.opencontainers.image.version="${VERSION}"

WORKDIR /app

# Install certificates only, then clean apt metadata to keep the image small.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && update-ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /build/target/release/rustfs-mcp /app/rustfs-mcp

# Run as non-root in runtime container.
USER nobody

ENTRYPOINT ["/app/rustfs-mcp"]
