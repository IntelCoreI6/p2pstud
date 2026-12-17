FROM rust:1.100.1-slim-bookworm@sha256:e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc AS builder
WORKDIR /build

RUN apt-get update && \
    apt-get install -y --no-install-recommends \
      pkg-config \
      libwebkit2gtk-4.1-dev \
      libssl-dev \
      libayatana-appindicator3-dev \
      librsvg2-dev && \
    rm -rf /var/lib/apt/lists/*

# Cache dependency compilation separately from source changes.
COPY Cargo.toml Cargo.lock ./
COPY src-tauri/Cargo.toml src-tauri/Cargo.toml

# Create stub src files so cargo can resolve deps without full source.
RUN mkdir -p src-tauri/src/bin dist && \
    echo 'fn main(){}' > src-tauri/src/main.rs && \
    echo 'fn main(){}' > src-tauri/src/bin/anchor.rs && \
    echo '' > src-tauri/src/lib.rs && \
    cargo build --release --locked --bin anchor 2>/dev/null || true

# Now copy the real source and do the proper build.
COPY src-tauri/src src-tauri/src
COPY src-tauri/build.rs src-tauri/tauri.conf.json src-tauri/
COPY src-tauri/capabilities src-tauri/capabilities
COPY src-tauri/icons src-tauri/icons
RUN touch src-tauri/src/main.rs src-tauri/src/bin/anchor.rs && \
    cargo build --release --locked --bin anchor

# ── Runtime image ──────────────────────────────────────────────────────────
FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --system p2pstud && \
    useradd --system --gid p2pstud --home-dir /var/lib/p2pstud --shell /usr/sbin/nologin p2pstud && \
    mkdir -p /var/lib/p2pstud && \
    chown -R p2pstud:p2pstud /var/lib/p2pstud

COPY --from=builder /build/target/release/anchor /usr/local/bin/anchor

# Persistent volumes — blob storage and TLS certificates.
VOLUME ["/var/lib/p2pstud", "/etc/letsencrypt"]

# Run as unprivileged non-root user (AUDIT-40).
USER p2pstud:p2pstud

# Relay (QUIC + TCP on 443) and certbot renewal (HTTP on 80).
EXPOSE 443/udp 443/tcp 80/tcp

HEALTHCHECK --interval=30s --timeout=5s --retries=3 \
    CMD ["/usr/local/bin/anchor", "--health-check"]

ENTRYPOINT ["/usr/local/bin/anchor"]
CMD ["--data-dir", "/var/lib/p2pstud", "--no-relay"]

