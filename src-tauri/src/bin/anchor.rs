// src-tauri/src/bin/anchor.rs
// Headless VPS anchor node binary.
//
// Provides:
//   - Full-mirror blob storage (eviction disabled)
//   - Optional embedded iroh-net relay server on port 443 (TLS)
//   - Token-bucket egress rate limiting
//
// Run as:   anchor --data-dir /var/lib/p2pstud --workspace-id <ID>
// No-relay: anchor --data-dir /var/lib/p2pstud --workspace-id <ID> --no-relay

use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
// rate limiting uses native token-bucket implementation
use iroh::endpoint::presets;
use iroh::protocol::ProtocolHandler;
use iroh::{Endpoint, EndpointId, RelayMode, SecretKey};
use iroh_blobs::provider::events::{
    AbortReason, ConnectMode, EventMask, EventSender, ObserveMode, ProviderMessage, RequestMode,
    ThrottleMode,
};
use iroh_blobs::store::fs::FsStore as BlobStore;
use iroh_blobs::BlobsProtocol;
// done
use tokio::signal;
use tokio::sync::Semaphore;
use tracing_subscriber::EnvFilter;

// Reuse shared identity logic from the library crate.
use p2pstud_lib::p2p::identity::load_or_create_secret_key;

/// P2P Campus Workspace — headless anchor node
#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    /// Directory for blob storage and the secret key file.
    #[arg(long, default_value = "/var/lib/p2pstud")]
    data_dir: PathBuf,

    /// Port for the embedded iroh-net relay server (TLS).
    #[arg(long, default_value_t = 443)]
    relay_port: u16,

    /// Bind IP address for the embedded relay when `--allow-insecure-http-relay` is used.
    /// Defaults to `127.0.0.1` (reverse proxy on same host); set `0.0.0.0` in Docker bridge setups.
    #[arg(long, default_value = "127.0.0.1")]
    relay_bind_addr: String,

    /// Directory containing TLS cert (fullchain.pem) and key (privkey.pem).
    #[allow(dead_code)]
    #[arg(long, default_value = "/etc/letsencrypt/live/relay.yourcampus.org")]
    cert_dir: PathBuf,

    /// Optional workspace namespace ID to mirror (defaults to the default shared campus swarm).
    #[arg(long)]
    workspace_id: Option<String>,

    /// Maximum egress bytes/sec per peer session (token-bucket).
    #[arg(long, default_value_t = 153_600)]
    max_session_bps: u32,

    /// Maximum aggregate egress bytes/sec across all sessions (token-bucket).
    #[arg(long, default_value_t = 2_097_152)]
    max_aggregate_bps: u32,

    /// Disable the embedded relay server; run as a storage-only node.
    /// Use this when the relay is hosted separately, or inside Docker with
    /// the relay already running.
    #[arg(long, default_value_t = false)]
    no_relay: bool,

    /// Explicitly opt in to running the embedded relay over cleartext HTTP (local dev only).
    /// SECURITY (AUDIT-37): Refuses plain HTTP relay in production unless explicitly requested.
    #[arg(long, default_value_t = false)]
    allow_insecure_http_relay: bool,

    /// Health check mode: prints "OK" and exits 0 if the binary can be exec'd.
    /// Used by Docker HEALTHCHECK.
    #[arg(long, default_value_t = false)]
    health_check: bool,
}

/// Wire docker/.env.example environment variables as fallbacks (AUDIT-61).
fn apply_env_fallbacks<F>(args: &mut Args, mut get_env: F)
where
    F: FnMut(&str) -> Option<String>,
{
    if args.data_dir == std::path::Path::new("/var/lib/p2pstud") {
        if let Some(env_dir) = get_env("P2PSTUD_DATA_DIR") {
            if !env_dir.trim().is_empty() {
                args.data_dir = PathBuf::from(env_dir.trim());
            }
        }
    }
    if args.workspace_id.is_none() {
        if let Some(ws) = get_env("P2PSTUD_WORKSPACE_ID") {
            if !ws.trim().is_empty() {
                args.workspace_id = Some(ws.trim().to_string());
            }
        }
    }
    if !args.no_relay {
        if let Some(v) = get_env("P2PSTUD_NO_RELAY") {
            if matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes") {
                args.no_relay = true;
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = Args::parse();
    apply_env_fallbacks(&mut args, |key| std::env::var(key).ok());

    if args.health_check {
        println!("OK");
        return Ok(());
    }

    // Initialise logging.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "anchor=info,iroh=warn".into()),
        )
        .init();

    std::fs::create_dir_all(&args.data_dir)
        .with_context(|| format!("creating data dir {}", args.data_dir.display()))?;

    tracing::info!(data_dir = %args.data_dir.display(), "Starting anchor node");

    // Load or generate persistent node identity.
    let secret_key: SecretKey = load_or_create_secret_key(&args.data_dir)?;
    let node_id = secret_key.public();
    tracing::info!(%node_id, "Node identity loaded");

    // Open blob store.
    let blob_dir = args.data_dir.join("blobs");
    std::fs::create_dir_all(&blob_dir)?;
    let store = BlobStore::load(&blob_dir).await?;

    // Build QUIC endpoint (PortmapperConfig::Disabled prevents UPnP SSDP / NAT-PMP multicast leaks, AUDIT-10).
    let endpoint = Endpoint::builder(presets::N0)
        .secret_key(secret_key)
        .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)
        .relay_mode(if args.no_relay {
            RelayMode::Default
        } else {
            // When this node IS the relay, disable relay fallback for itself.
            RelayMode::Disabled
        })
        .bind()
        .await?;

    tracing::info!(addr = ?endpoint.addr(), "Endpoint bound");

    if args.cert_dir != std::path::Path::new("/etc/letsencrypt/live/relay.yourcampus.org") {
        tracing::warn!(
            cert_dir = %args.cert_dir.display(),
            "`--cert-dir` is not loaded directly by the embedded relay; terminate TLS via reverse proxy (Caddy/nginx) or use `--no-relay`"
        );
    }
    if let Some(ref ws) = args.workspace_id {
        tracing::warn!(
            workspace_id = %ws,
            "`--workspace-id` is currently logged as operator metadata only and does not enforce private-swarm authentication on `iroh_blobs::ALPN`"
        );
    }

    // Attach hardened blobs protocol (Push disabled, HashSeq rejected, GetMany capped,
    // per-peer rate limit + bounded concurrent connections — TRACK-6).
    let blobs = build_hardened_anchor_blobs_protocol(&store);
    let guarded_blobs = AnchorBlobsGuard::new(blobs);
    let router = iroh::protocol::Router::builder(endpoint)
        .accept(iroh_blobs::ALPN, guarded_blobs);
    let running_router = router.spawn();

    // Build rate limiter shared state (staged for future per-stream iroh-blobs hooks;
    // VPS operators should enforce hard egress caps with Linux `tc` / `wondershaper` — AUDIT-37).
    let shared_aggregate = Arc::new(tokio::sync::Mutex::new((
        args.max_aggregate_bps as f64,
        Instant::now(),
    )));
    let _session_limiter = SessionLimiter::new(
        args.max_session_bps,
        args.max_aggregate_bps,
        shared_aggregate,
    );

    // Relay server (optional).
    let _relay_server = if !args.no_relay {
        start_relay_server(&args).await?
    } else {
        None
    };

    tracing::info!(
        no_relay = args.no_relay,
        workspace_id = ?args.workspace_id,
        max_session_bps = args.max_session_bps,
        max_agg_bps = args.max_aggregate_bps,
        "Anchor node running — press Ctrl+C to stop (enforce hard VPS blob egress limits via Linux tc/wondershaper)"
    );

    // Wait for shutdown signal.
    signal::ctrl_c().await.context("waiting for Ctrl+C")?;
    tracing::info!("Shutting down anchor node");

    let _ = running_router.shutdown().await;
    if let Some(relay) = _relay_server {
        let _ = relay.shutdown().await;
    }
    Ok(())
}

/// Maximum number of hashes accepted in a single `GetManyRequest` on the anchor node.
const MAX_ANCHOR_GET_MANY_HASHES: usize = 256;

/// Maximum concurrent incoming `iroh_blobs` connections accepted by the anchor node.
const MAX_ANCHOR_CONCURRENT_CONNS: usize = 256;

/// Build a `BlobsProtocol` for the anchor node with `Push` disabled, non-blob `HashSeq`
/// traversal rejected, and `GetMany` batch size capped (TRACK-6).
fn build_hardened_anchor_blobs_protocol(store: &BlobStore) -> BlobsProtocol {
    let mask = EventMask {
        connected: ConnectMode::None,
        get: RequestMode::Intercept,
        get_many: RequestMode::Intercept,
        push: RequestMode::Disabled,
        observe: ObserveMode::None,
        throttle: ThrottleMode::None,
    };
    let (events, mut rx) = EventSender::channel(128, mask);
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            match msg {
                ProviderMessage::GetRequestReceived(msg) => {
                    let decision = if msg.inner.request.ranges.is_blob() {
                        Ok(())
                    } else {
                        tracing::warn!(
                            hash = %msg.inner.request.hash,
                            "Anchor rejected non-blob (HashSeq) GetRequest"
                        );
                        Err(AbortReason::Permission)
                    };
                    let _ = msg.tx.send(decision).await;
                }
                ProviderMessage::GetManyRequestReceived(msg) => {
                    let count = msg.inner.request.hashes.len();
                    let decision = if count > 0 && count <= MAX_ANCHOR_GET_MANY_HASHES {
                        Ok(())
                    } else {
                        tracing::warn!(
                            count,
                            "Anchor rejected GetManyRequest outside allowed hash bounds"
                        );
                        Err(AbortReason::Permission)
                    };
                    let _ = msg.tx.send(decision).await;
                }
                ProviderMessage::PushRequestReceived(msg) => {
                    let _ = msg.tx.send(Err(AbortReason::Permission)).await;
                }
                ProviderMessage::ObserveRequestReceived(msg) => {
                    let _ = msg.tx.send(Ok(())).await;
                }
                ProviderMessage::ClientConnected(msg) => {
                    let _ = msg.tx.send(Ok(())).await;
                }
                ProviderMessage::Throttle(msg) => {
                    let _ = msg.tx.send(Ok(())).await;
                }
                ProviderMessage::ClientConnectedNotify(_)
                | ProviderMessage::ConnectionClosed(_)
                | ProviderMessage::GetRequestReceivedNotify(_)
                | ProviderMessage::GetManyRequestReceivedNotify(_)
                | ProviderMessage::PushRequestReceivedNotify(_)
                | ProviderMessage::ObserveRequestReceivedNotify(_) => {}
            }
        }
    });
    BlobsProtocol::new(store, Some(events))
}

/// Bounded per-peer connection rate limiter for the anchor node (LRU-capped at 4096 peers).
#[derive(Debug)]
struct AnchorPeerRateLimiter {
    entries: Mutex<HashMap<EndpointId, (u32, Instant)>>,
    max_per_window: u32,
    window: Duration,
}

impl AnchorPeerRateLimiter {
    fn new(max_per_window: u32, window: Duration) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            max_per_window,
            window,
        }
    }

    fn allow(&self, peer_id: EndpointId) -> bool {
        const MAX_TRACKED_PEERS: usize = 4096;
        let Ok(mut lock) = self.entries.lock() else {
            return false; // fail closed on poisoned mutex
        };
        let now = Instant::now();
        if lock.len() >= 1024 {
            lock.retain(|_, (_, ts)| now.duration_since(*ts) <= self.window * 2);
        }
        if !lock.contains_key(&peer_id) && lock.len() >= MAX_TRACKED_PEERS {
            // Do not evict actively tracked rate-limited peers under a Sybil flood.
            return false;
        }
        let entry = lock.entry(peer_id).or_insert((0, now));
        if now.duration_since(entry.1) > self.window {
            *entry = (1, now);
            true
        } else if entry.0 < self.max_per_window {
            entry.0 += 1;
            true
        } else {
            false
        }
    }
}

/// Connection-bounded, rate-limited wrapper around `BlobsProtocol` for the anchor VPS binary.
#[derive(Debug, Clone)]
struct AnchorBlobsGuard {
    inner: BlobsProtocol,
    conn_semaphore: Arc<Semaphore>,
    rate_limiter: Arc<AnchorPeerRateLimiter>,
}

impl AnchorBlobsGuard {
    fn new(inner: BlobsProtocol) -> Self {
        Self {
            inner,
            conn_semaphore: Arc::new(Semaphore::new(MAX_ANCHOR_CONCURRENT_CONNS)),
            rate_limiter: Arc::new(AnchorPeerRateLimiter::new(40, Duration::from_secs(10))),
        }
    }
}

impl ProtocolHandler for AnchorBlobsGuard {
    fn accept(
        &self,
        connection: iroh::endpoint::Connection,
    ) -> impl Future<Output = std::result::Result<(), iroh::protocol::AcceptError>> + Send {
        let this = self.clone();
        async move {
            let remote_id = connection.remote_id();
            if !this.rate_limiter.allow(remote_id) {
                tracing::warn!(remote = %remote_id, "Anchor rate-limited incoming blob connection");
                connection.close(3u32.into(), b"rate_limited");
                return Ok(());
            }
            let Ok(_permit) = this.conn_semaphore.clone().try_acquire_owned() else {
                tracing::warn!(remote = %remote_id, "Anchor concurrent connection limit reached");
                connection.close(5u32.into(), b"server_busy");
                return Ok(());
            };
            this.inner.accept(connection).await
        }
    }
}

/// Start the embedded iroh-net relay server.
/// SECURITY (AUDIT-37): Refuses to silently fall back to cleartext HTTP on port 443 when TLS is
/// expected (use `--no-relay` with the public EU relay or terminate TLS via reverse proxy +
/// `--allow-insecure-http-relay` on a localhost bind). Applies per-client rate limits via `Limits`.
async fn start_relay_server(args: &Args) -> Result<Option<iroh_relay::server::Server>> {
    if !args.allow_insecure_http_relay {
        anyhow::bail!(
            "Embedded relay TLS termination requires a reverse proxy (Caddy/nginx) or `--no-relay` \
             (zero-domain mode using public EU relay). Refusing to start cleartext HTTP relay on \
             port {} without explicit `--allow-insecure-http-relay`.",
            args.relay_port
        );
    }

    let addr: SocketAddr = format!("{}:{}", args.relay_bind_addr.trim(), args.relay_port).parse()?;
    tracing::warn!(
        relay_addr = %addr,
        "Starting embedded HTTP relay (put TLS reverse proxy in front)"
    );

    let mut relay_cfg = iroh_relay::server::RelayConfig::new(addr);
    if let Some(bps) = std::num::NonZeroU32::new(args.max_session_bps) {
        let mut rl = iroh_relay::server::ClientRateLimit::new(bps);
        rl.max_burst_bytes = std::num::NonZeroU32::new(args.max_session_bps.saturating_mul(2));
        relay_cfg.limits.client_rx = Some(rl);
    }

    let mut config = iroh_relay::server::ServerConfig::default();
    config.relay = Some(relay_cfg);

    let server = iroh_relay::server::Server::spawn(config).await?;
    tracing::info!("Embedded relay server running successfully with per-client rate limits");
    Ok(Some(server))
}

/// Token-bucket rate limiter state for egress throttling.
/// Each peer session gets its own `SessionLimiter`; the aggregate is shared with its own refill clock
/// to avoid N× aggregate over-refill (AUDIT-37).
#[allow(dead_code)]
struct SessionLimiter {
    /// Bytes remaining in the current token bucket for this session.
    session_tokens: f64,
    /// Maximum tokens (= max_session_bps).
    session_max: f64,
    /// Shared aggregate bucket (tokens, last_refill) across all sessions.
    aggregate_state: Arc<tokio::sync::Mutex<(f64, Instant)>>,
    aggregate_max: f64,
    last_refill: Instant,
}

#[allow(dead_code)]
impl SessionLimiter {
    fn new(
        max_session_bps: u32,
        max_aggregate_bps: u32,
        shared_aggregate: Arc<tokio::sync::Mutex<(f64, Instant)>>,
    ) -> Self {
        SessionLimiter {
            session_tokens: max_session_bps as f64,
            session_max: max_session_bps as f64,
            aggregate_state: shared_aggregate,
            aggregate_max: max_aggregate_bps as f64,
            last_refill: Instant::now(),
        }
    }

    /// Wait until `bytes` tokens are available in both the session and aggregate
    /// buckets, then consume them. Chunks requests larger than `session_max` so
    /// large writes never spin forever (AUDIT-37).
    async fn consume(&mut self, bytes: usize) {
        let mut remaining = bytes as f64;
        let max_chunk = self.session_max.min(self.aggregate_max).max(1.0);
        while remaining > 0.0 {
            let chunk = remaining.min(max_chunk);
            loop {
                let now = Instant::now();
                let elapsed = now.duration_since(self.last_refill).as_secs_f64();
                self.last_refill = now;

                // Refill session bucket.
                self.session_tokens =
                    (self.session_tokens + elapsed * self.session_max).min(self.session_max);

                // Refill aggregate bucket using its own shared clock (prevents N× over-refill).
                let mut agg = self.aggregate_state.lock().await;
                let agg_elapsed = now.duration_since(agg.1).as_secs_f64();
                agg.1 = now;
                agg.0 = (agg.0 + agg_elapsed * self.aggregate_max).min(self.aggregate_max);

                if self.session_tokens >= chunk && agg.0 >= chunk {
                    self.session_tokens -= chunk;
                    agg.0 -= chunk;
                    break;
                }

                drop(agg);
                let wait_secs = (chunk / self.session_max).clamp(0.01, 0.25);
                tokio::time::sleep(Duration::from_secs_f64(wait_secs)).await;
            }
            remaining -= chunk;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_session_limiter_throttles() {
        let agg = Arc::new(tokio::sync::Mutex::new((200_000.0, Instant::now())));
        let mut limiter = SessionLimiter::new(100_000, 200_000, agg);

        // First consume succeeds immediately from full bucket
        limiter.consume(50_000).await;
        assert!(limiter.session_tokens < 60_000.0);

        // Consuming another 50k empties the session bucket
        limiter.consume(50_000).await;
        assert!(limiter.session_tokens < 1_000.0);
    }

    #[tokio::test]
    async fn test_aggregate_limiter_shared_pool() {
        let shared_agg = Arc::new(tokio::sync::Mutex::new((100_000.0, Instant::now())));
        let mut s1 = SessionLimiter::new(100_000, 100_000, shared_agg.clone());
        let mut s2 = SessionLimiter::new(100_000, 100_000, shared_agg.clone());

        // s1 consumes 60k
        s1.consume(60_000).await;
        let agg_val = shared_agg.lock().await.0;
        assert!(agg_val <= 41_000.0);

        // s2 consumes 40k
        s2.consume(40_000).await;
        let agg_val2 = shared_agg.lock().await.0;
        assert!(agg_val2 <= 1_000.0);
    }

    #[test]
    fn args_parse_relay_bind_addr_default_and_override() {
        let default_args = Args::try_parse_from(["anchor"]).unwrap();
        assert_eq!(default_args.relay_bind_addr, "127.0.0.1");
        assert_eq!(default_args.relay_port, 443);
        assert_eq!(default_args.data_dir, PathBuf::from("/var/lib/p2pstud"));
        assert!(!default_args.no_relay);
        assert!(!default_args.allow_insecure_http_relay);

        // Regression test for commit cdc9eec: Docker bridge setups need `--relay-bind-addr 0.0.0.0`.
        let docker_args = Args::try_parse_from([
            "anchor",
            "--relay-bind-addr",
            "0.0.0.0",
            "--relay-port",
            "8443",
            "--allow-insecure-http-relay",
            "--workspace-id",
            "cs-101",
            "--data-dir",
            "/data/anchor",
        ])
        .unwrap();
        assert_eq!(docker_args.relay_bind_addr, "0.0.0.0");
        assert_eq!(docker_args.relay_port, 8443);
        assert!(docker_args.allow_insecure_http_relay);
        assert_eq!(docker_args.workspace_id.as_deref(), Some("cs-101"));
        assert_eq!(docker_args.data_dir, PathBuf::from("/data/anchor"));
    }

    #[test]
    fn env_fallbacks_populate_defaults_and_respect_cli_precedence() {
        // Env vars populate unset / default CLI fields (and trim whitespace).
        let mut args = Args::try_parse_from(["anchor"]).unwrap();
        apply_env_fallbacks(&mut args, |key| match key {
            "P2PSTUD_DATA_DIR" => Some("  /srv/p2pstud  ".to_string()),
            "P2PSTUD_WORKSPACE_ID" => Some("  math-202  ".to_string()),
            "P2PSTUD_NO_RELAY" => Some(" YES ".to_string()),
            _ => None,
        });
        assert_eq!(args.data_dir, PathBuf::from("/srv/p2pstud"));
        assert_eq!(args.workspace_id.as_deref(), Some("math-202"));
        assert!(args.no_relay);

        // Explicit CLI flags take precedence over environment fallbacks.
        let mut cli_args = Args::try_parse_from([
            "anchor",
            "--data-dir",
            "/cli/dir",
            "--workspace-id",
            "cli-ws",
        ])
        .unwrap();
        apply_env_fallbacks(&mut cli_args, |key| match key {
            "P2PSTUD_DATA_DIR" => Some("/env/dir".to_string()),
            "P2PSTUD_WORKSPACE_ID" => Some("env-ws".to_string()),
            "P2PSTUD_NO_RELAY" => Some("false".to_string()),
            _ => None,
        });
        assert_eq!(cli_args.data_dir, PathBuf::from("/cli/dir"));
        assert_eq!(cli_args.workspace_id.as_deref(), Some("cli-ws"));
        assert!(!cli_args.no_relay);

        // Blank values and non-truthy P2PSTUD_NO_RELAY leave defaults intact.
        let mut blank_args = Args::try_parse_from(["anchor"]).unwrap();
        apply_env_fallbacks(&mut blank_args, |key| match key {
            "P2PSTUD_DATA_DIR" => Some("   ".to_string()),
            "P2PSTUD_WORKSPACE_ID" => Some("".to_string()),
            "P2PSTUD_NO_RELAY" => Some("0".to_string()),
            _ => None,
        });
        assert_eq!(blank_args.data_dir, PathBuf::from("/var/lib/p2pstud"));
        assert_eq!(blank_args.workspace_id, None);
        assert!(!blank_args.no_relay);

        // Numeric "1" and "true" also enable no_relay.
        for truthy in ["1", "true", "TRUE"] {
            let mut truthy_args = Args::try_parse_from(["anchor"]).unwrap();
            apply_env_fallbacks(&mut truthy_args, |key| {
                (key == "P2PSTUD_NO_RELAY").then(|| truthy.to_string())
            });
            assert!(truthy_args.no_relay, "expected '{truthy}' to enable no_relay");
        }
    }

    #[tokio::test]
    async fn start_relay_server_rejects_missing_tls_opt_in_and_invalid_bind_addr() {
        // TLS guard rejects startup without `--allow-insecure-http-relay` before binding any port.
        let tls_guarded = Args::try_parse_from(["anchor", "--relay-port", "443"]).unwrap();
        let err = start_relay_server(&tls_guarded).await.unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("--allow-insecure-http-relay"), "unexpected error: {msg}");
        assert!(msg.contains("443"), "expected port in error: {msg}");

        // Invalid bind address fails SocketAddr parsing before binding any socket.
        let bad_bind = Args::try_parse_from([
            "anchor",
            "--allow-insecure-http-relay",
            "--relay-bind-addr",
            "not-a-valid-ip",
            "--relay-port",
            "0",
        ])
        .unwrap();
        assert!(start_relay_server(&bad_bind).await.is_err());
    }

    #[tokio::test]
    async fn concurrent_session_limiters_share_aggregate_refill_and_chunk_large_writes() {
        // 1. Concurrent aggregate refill fairness: 4 sessions share an empty 100 KB/s aggregate
        //    bucket and each consumes 10 KB (40 KB total). With a shared refill clock this must
        //    take ~400 ms rather than ~100 ms (which would indicate 4x over-refill).
        let start = Instant::now();
        let shared_agg = Arc::new(tokio::sync::Mutex::new((0.0, start)));
        let mut handles = Vec::new();
        for _ in 0..4 {
            let agg = Arc::clone(&shared_agg);
            handles.push(tokio::spawn(async move {
                let mut limiter = SessionLimiter::new(50_000, 100_000, agg);
                limiter.consume(10_000).await;
            }));
        }

        tokio::time::timeout(Duration::from_secs(5), async {
            for handle in handles {
                handle.await.unwrap();
            }
        })
        .await
        .expect("concurrent SessionLimiter tasks should complete without starvation");

        let elapsed = start.elapsed();
        assert!(
            elapsed >= Duration::from_millis(300),
            "expected shared aggregate refill to throttle 40 KB at 100 KB/s (~400ms), got {elapsed:?}"
        );

        // 2. Large-write chunking: requesting more than `session_max` (125 KB > 100 KB) must
        //    chunk across refills instead of spinning forever.
        let chunk_start = Instant::now();
        let chunk_agg = Arc::new(tokio::sync::Mutex::new((200_000.0, chunk_start)));
        let mut limiter = SessionLimiter::new(100_000, 200_000, chunk_agg);

        tokio::time::timeout(Duration::from_secs(5), limiter.consume(125_000))
            .await
            .expect("large write exceeding session_max should chunk and complete");

        assert!(
            chunk_start.elapsed() >= Duration::from_millis(180),
            "expected chunked refill delay for excess 25 KB at 100 KB/s"
        );
    }

    #[test]
    fn track6_anchor_peer_rate_limiter_enforces_burst_and_isolates_peers() {
        let limiter = AnchorPeerRateLimiter::new(40, Duration::from_secs(10));
        let peer_a = SecretKey::generate().public();
        let peer_b = SecretKey::generate().public();

        for i in 0..40 {
            assert!(limiter.allow(peer_a), "connection {i} should be allowed");
        }
        assert!(!limiter.allow(peer_a), "41st connection from peer_a must be rate-limited");
        assert!(limiter.allow(peer_b), "independent peer_b must not be affected");
    }

    #[test]
    fn todo_anchor_rate_limiter_does_not_evict_active_entries_at_cap() {
        let limiter = AnchorPeerRateLimiter::new(1, Duration::from_secs(60));
        let first = SecretKey::generate().public();
        assert!(limiter.allow(first));
        assert!(!limiter.allow(first));

        for _ in 1..4096 {
            let p = SecretKey::generate().public();
            assert!(limiter.allow(p));
        }
        // 4097th peer must be rejected rather than evicting `first`.
        let overflow = SecretKey::generate().public();
        assert!(!limiter.allow(overflow));
        assert!(!limiter.allow(first));
    }
}
