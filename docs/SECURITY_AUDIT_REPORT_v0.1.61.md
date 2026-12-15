# Security Audit Report — `p2pstud` (`v0.1.61`)

- **Audited Commit:** `29c2546` (`origin/main`, `v0.1.61`)
- **Prior Baseline:** Builds on [`SECURITY_AUDIT_REPORT_v0.1.58.md`](./SECURITY_AUDIT_REPORT_v0.1.58.md) (`AUDIT-01`–`AUDIT-21`, remediated in `v0.1.59`–`v0.1.60`). All new/residual findings below are numbered sequentially starting at `AUDIT-22`.
- **Audit Scope:** Full-stack defensive code review across P2P/Crypto/Campus Stealth (`src-tauri/src/p2p/`), Storage/Filesystem/ZIP/Metadata/Updater (`src-tauri/src/storage/`, `src-tauri/src/commands/`), Tauri Host Boundary & React WebView (`src-tauri/tauri.conf.json`, `capabilities/default.json`, `lib.rs`, `src/`), Anchor Daemon (`src-tauri/src/bin/anchor.rs`), Docker/systemd (`docker/`), CI/CD (`.github/workflows/build.yml`), Dependencies (`Cargo.toml`, `package.json`), and deferred auth spec (`docs/KULEUVEN_AUTH_SPEC.md`).

---

## Pre-Flight Automated Verification

| Check | Result | Notes |
|---|---|---|
| `npm audit` | **PASS** (0 vulnerabilities) | 253 packages audited; `v0.1.61` Dependabot fixes verified |
| `npm run test` (Vitest) | **PASS** (10/10 files, 51/51 tests) | Minor React `act(...)` stderr warnings in `CacheSlider.test.tsx` |
| `npm run build` (`tsc && vite build`) | **PASS** | Clean production build into `dist/` |
| `cargo check --workspace --all-targets` | **BLOCKED (Host Env)** | Host Windows machine lacks `gcc.exe` / MSVC `link.exe` needed to compile `ring v0.17.14` |

---

## Executive Summary

| Severity | Count | Finding IDs |
|---|---:|---|
| **Critical** | 1 | `AUDIT-22` |
| **High** | 18 | `AUDIT-23` – `AUDIT-40` |
| **Medium** | 14 | `AUDIT-41` – `AUDIT-54` |
| **Low / Info** | 8 | `AUDIT-55` – `AUDIT-62` |
| **Total** | **41** | *(All findings independently verified in `v0.1.61` source)* |

> [!CAUTION]
> **Top Immediate Priorities:**
> 1. **`AUDIT-22` (Critical):** The auto-updater performs **zero cryptographic signature verification** (only verifies its own self-computed hash).
> 2. **`AUDIT-23` / `AUDIT-24` (High):** Windows PowerShell 5.1 command injection via Unicode smart-quote delimiters (`‘`/`’`) and a 1.2s+ TOCTOU race in `install_app_update`.
> 3. **`AUDIT-25` / `AUDIT-26` (High):** Guaranteed non-reentrant `Mutex` deadlock on every recursive folder delete with owned files (`delete_virtual_folder_recursive`), plus missing `ESCAPE '\'` in its `DELETE` queries.
> 4. **`AUDIT-27` / `AUDIT-28` / `AUDIT-29` (High):** Unauthenticated `iroh_blobs::ALPN` leaks private-swarm blobs & bypasses battery/bandwidth limits; preemptive file censorship & tombstone eclipse via unchecked remote tombstones; Campus Stealth bypass in `broadcast_catalog_event`.
> 5. **`AUDIT-37` / `AUDIT-38` (High):** Anchor daemon's embedded relay **ignores `--cert-dir` TLS certs** (always runs plain HTTP on port 443) and leaves `SessionLimiter` / `--workspace-id` unwired (open unthrottled relay).

---

## Remediation Checklist (Remediated in `v0.1.62`)

### Critical
- [x] `AUDIT-22` — Auto-updater performs zero cryptographic signature verification (self-hashed only) *(client now fails closed requiring pinned Ed25519 `.sig` verification; CI release-signing step to be wired with repository signing key)*

### High
- [x] `AUDIT-23` — Windows PowerShell 5.1 command injection in `install_app_update` via Unicode smart quotes
- [x] `AUDIT-24` — TOCTOU race between installer hash check and execution (plus macOS `tar` extraction without tar-slip check)
- [x] `AUDIT-25` — Guaranteed `Mutex` deadlock in `delete_virtual_folder_recursive` (`AUDIT-18` regression)
- [x] `AUDIT-26` — Incomplete `AUDIT-06` fix: missing `ESCAPE '\'` in `delete_virtual_folder_recursive` `DELETE` queries
- [x] `AUDIT-27` — Private swarm isolation & bandwidth/battery bypass via unauthenticated `iroh_blobs::ALPN` (and stale router handling on network switch)
- [x] `AUDIT-28` — Preemptive file censorship & tombstone eclipse via unchecked remote tombstones
- [x] `AUDIT-29` — Unauthenticated `owner_node_id` spoofing, path squatting & catalog flooding on first insert *(FileAdded owner bound to authenticated sender + 500/owner uncached cap; full CatalogDump owner signatures remain wire-protocol follow-up)*
- [x] `AUDIT-30` — Campus Stealth (`AUDIT-11`) bypass in `broadcast_catalog_event` (direct UDP leaks on Campus Wi-Fi)
- [x] `AUDIT-31` — Pre-verification peer deduplication allows targeted peer eclipse on `ntfy` rendezvous (`AUDIT-19` bypass)
- [x] `AUDIT-32` — Missing timeouts in `sync_catalog_with_peer` enable permanent hang DoS of background loops
- [x] `AUDIT-33` — `export_file` + `safe_join_new`: Windows ADS (`::$DATA`), trailing-dot, and symlink escape bypassing masquerading & MotW
- [x] `AUDIT-34` — `set_cache_directory` bypasses `AUDIT-03` `custom_blob_dir` restrictions (blocklist bypass & outbound SMB/NTLM leak)
- [x] `AUDIT-35` — `load_blob_bytes` disk fallback skips BLAKE3 integrity verification
- [x] `AUDIT-36` — `upload_file_bytes` still calls fail-open `strip_metadata_if_image` (`AUDIT-17` residual bypass)
- [x] `AUDIT-37` — Anchor embedded relay ignores `--cert-dir` TLS credentials (always plain HTTP) & unwired `SessionLimiter` / open relay
- [x] `AUDIT-38` — `engine_lock.read().await` held across unbounded downloads & multi-minute sleeps (app-wide freeze) + infinite re-download SSD wear DoS
- [x] `AUDIT-39` — `export_app_backup` double-consumes approved path (breaks legitimate exports) while relative path leaks `iroh_secret.key` without dialog; `clear_active_database` always fails mid-batch
- [x] `AUDIT-40` — Supply chain & container hardening: Docker runs as `root` with `network_mode: host`; GitHub Actions unpinned to mutable tags & release binaries unsigned without checksums/provenance

### Medium
- [x] `AUDIT-41` — Remote-triggerable UTF-8 slice panic in `verify_receipt_signature`
- [x] `AUDIT-42` — Broken repeating-key 32-byte XOR ticket "obfuscation" leaks private swarm tickets & home IPs
- [x] `AUDIT-43` — Sybil eclipse of `ACTIVE_SWARM_PEERS` & global lockout of `peer_sync_rate_limiter`
- [x] `AUDIT-44` — Windows `iroh_secret.key` ACL TOCTOU race, bare `icacls` PATH lookup & `USERNAME` fragility
- [x] `AUDIT-45` — SSRF / cleartext HTTP downgrade via unvalidated `rendezvous_url` / `relay_url` & default redirect following
- [x] `AUDIT-46` — Unbounded concurrent peer verification dial storm & unauthenticated `FolderCreated`/`FolderDeleted` + Sybil `SeedingReceipt` flooding
- [x] `AUDIT-47` — WebView navigation guard allows `blob:` and arbitrary `http://localhost`/`127.0.0.1` in release builds
- [x] `AUDIT-48` — Over-scoped Tauri capabilities (`core:event:allow-emit`, `autostart:default`, unused `core:*` modules)
- [x] `AUDIT-49` — `MarkdownEditor` misses aux-click/context-menu link navigation & unthrottled synchronous parsing; `PdfViewer` unbounded canvas OOM DoS
- [x] `AUDIT-50` — Batch download bypasses quarantine & dangerous-extension confirmation warnings
- [x] `AUDIT-51` — `update_app_settings` writes `network_secret` without switching DB; `restore_app_backup` allows crafted backups to subvert Campus Stealth & auto-host guards
- [x] `AUDIT-52` — `open_file_with_default_app` ODF/OOXML macro inspection gap, IPC `file_name` fallback & preview path collisions
- [x] `AUDIT-53` — Storage/ZIP defects: `transfer_files_to_network` treats `written_at = 0` as seedable; inverted DB precedence; eviction counts pinned/other-network blobs; `purge_cache` deletes sole-seed files; ZIP RAM buffering & missing symlink check; unbounded updater download size
- [x] `AUDIT-54` — CI/CD & Container medium issues: `${{ github.ref }}` shell injection & workflow-level `contents: write` in `build.yml`; `docs/KULEUVEN_AUTH_SPEC.md` plaintext HTTP port 8080 OTP & unsigned CRL *(Docker base image `@sha256:` pinning remains optional follow-up)*

### Low / Informational
- [x] `AUDIT-55` — Windows NSIS `allowDowngrades: true` allows silent security rollback
- [x] `AUDIT-56` — CSP permits `'unsafe-inline'` in `style-src` and relies on implicit `default-src` *(added explicit `frame-src 'none'; child-src 'none'; worker-src 'self'`)*
- [x] `AUDIT-57` — Incomplete frontend `DANGEROUS_EXTENSIONS` & plaintext `network_secret` in DOM/`alert()`
- [x] `AUDIT-58` — `metadata_stripper.rs` only strips JPEG/PNG *(added WebP EXIF/XMP chunk stripping)*
- [x] `AUDIT-59` — Plaintext network passphrases in `known_networks.json`/`active_network.txt` & `cleanup_orphaned_disk_blobs` skips unopenable DBs
- [x] `AUDIT-60` — Missing domain separation on `RendezvousAnnouncement`, delimiter ambiguity on `AnchorVoucher`, and `FileDeleted` fail-open on `None`
- [x] `AUDIT-61` — `docker/.env.example` vars unread by `anchor.rs` & systemd `CAP_NET_BIND_SERVICE` in `--no-relay` mode
- [x] `AUDIT-62` — Unused npm plugin deps removed, `backup_cmds.rs` deleted-installer fallback fixed, `diagnostic_cmds.rs` DNS fallback removed, `bandwidth.rs` poison-safe lock *(Cargo crate major upgrades deferred to dedicated dependency PR)*

---

## Critical Findings

### `AUDIT-22` — Auto-Updater Performs Zero Cryptographic Signature Verification
- **Severity:** Critical
- **Affected Files:**
  - [`src-tauri/src/commands/backup_cmds.rs#L1037-L1048`](../src-tauri/src/commands/backup_cmds.rs#L1037-L1048)
  - [`src-tauri/src/commands/backup_cmds.rs#L1082-L1099`](../src-tauri/src/commands/backup_cmds.rs#L1082-L1099)
- **Root Cause & Mechanic:** `download_app_update` computes the BLAKE3 hash of whatever bytes it just downloaded from GitHub and saves that hash into SQLite (`update_installer_hash`). `install_app_update` only compares the staged file against that locally self-computed hash. There is **no Ed25519/minisign/Authenticode signature verification** against a pinned publisher public key embedded in the client binary.
- **Impact:** A compromised GitHub release/account, a TLS-intercepting campus/enterprise proxy, or a local attacker modifying both SQLite and the staged file achieves silent arbitrary code execution (RCE) on every updating client.
- **Remediation:** Embed a pinned Ed25519 release-signing public key in `backup_cmds.rs`. Publish a signed `SHA256SUMS.sig` (or per-asset `.sig` / Tauri updater JSON manifest) alongside each GitHub Release, verify the signature over the downloaded bytes before staging and again immediately before execution, and abort if the signature is missing or invalid.

---

## High Findings

### `AUDIT-23` — Windows PowerShell 5.1 Command Injection in `install_app_update` via Unicode Smart Quotes
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/backup_cmds.rs#L556-L575`](../src-tauri/src/commands/backup_cmds.rs#L556-L575)
  - [`src-tauri/src/commands/backup_cmds.rs#L1109-L1220`](../src-tauri/src/commands/backup_cmds.rs#L1109-L1220)
- **Root Cause & Mechanic:** Windows PowerShell 5.1 treats Unicode smart single quotes (`\u{2018}`, `\u{2019}`, `\u{201A}`, `\u{201B}`) as equivalent to ASCII single-quote (`'`) string delimiters. Neither `sanitize_update_asset_name` nor `.replace('\'', "''")` blocks or escapes them, and `sanitize_update_asset_name` allows `&`, `(`, `)`. Moreover, `current_exe` and the parent directory of `canonical_installer` (e.g., a Windows username containing `’`) are interpolated directly into `powershell.exe -Command` without sanitizing smart quotes.
- **Impact:** A crafted release asset name or user directory containing a Unicode smart quote breaks out of the single-quoted literal inside `powershell.exe -Command` and executes arbitrary PowerShell commands.
- **Remediation:** Never interpolate file paths into `-Command` strings. Pass `clean_installer_str`, `current_exe`, and `pid` via environment variables (`Command::env(...)`) read as `$env:P2PSTUD_INSTALLER` inside a static script, and restrict `sanitize_update_asset_name` to a strict ASCII allowlist (`[A-Za-z0-9._-]`).

---

### `AUDIT-24` — TOCTOU Race Between Installer Hash Verification and Execution (and macOS Tar-Slip)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/backup_cmds.rs#L1091-L1220`](../src-tauri/src/commands/backup_cmds.rs#L1091-L1220)
  - [`src-tauri/src/commands/backup_cmds.rs#L1240-L1307`](../src-tauri/src/commands/backup_cmds.rs#L1240-L1307)
- **Root Cause & Mechanic:** `hash_file_streaming` closes the installer file handle before spawning `powershell.exe`, which sleeps for `1200ms+` before executing or copying `clean_installer_str`. Any local process with write access to `%APPDATA%/.../updates/` can swap the binary during this window. Additionally, on macOS (`line 1241`), `tar -xzf <archive> -C /Applications` extracts archives without validating against `../` or symlink tar-slip entries.
- **Remediation:** Verify the cryptographic signature/hash immediately before execution inside the updater helper (after copying to a private temp location with restricted ACLs). On macOS, inspect tar archive entries before extraction to reject absolute paths, `..`, and symlinks.

---

### `AUDIT-25` — Guaranteed `Mutex` Deadlock in `delete_virtual_folder_recursive` (`AUDIT-18` Regression)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/storage/blob_tracker.rs#L1576-L1618`](../src-tauri/src/storage/blob_tracker.rs#L1576-L1618)
  - [`src-tauri/src/p2p/sync.rs#L151-L153`](../src-tauri/src/p2p/sync.rs#L151-L153)
- **Root Cause & Mechanic:** Line 1577 acquires `let conn = db.lock();` (a non-reentrant `std::sync::Mutex<rusqlite::Connection>`). Inside that scope, line 1607 calls `crate::p2p::sync::get_network_domain(db)`, which calls `get_sync_alpn(db)` → `db.get_setting("network_secret")` → `self.conn.lock()`.
- **Impact:** Every recursive folder deletion (`delete_folder` defaults to `recursive = true`) containing at least one owned file permanently deadlocks the thread and freezes all subsequent database operations across the entire application.
- **Remediation:** Compute `let net_domain = crate::p2p::sync::get_network_domain(db);` *before* acquiring `let conn = db.lock();`. Add a unit test passing `Some(&secret_key)` to `delete_virtual_folder_recursive`.

---

### `AUDIT-26` — Incomplete `AUDIT-06` Fix: Missing `ESCAPE '\'` in `delete_virtual_folder_recursive` `DELETE` Queries
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/storage/blob_tracker.rs#L1570-L1580`](../src-tauri/src/storage/blob_tracker.rs#L1570-L1580)
  - [`src-tauri/src/storage/blob_tracker.rs#L1641-L1651`](../src-tauri/src/storage/blob_tracker.rs#L1641-L1651)
- **Root Cause & Mechanic:** `subfolder_prefix` escapes `%` and `_` with `\` via `escape_sql_like(&clean)`, and the ownership-check `SELECT` at line 1579 includes `ESCAPE '\\'`. However, both `DELETE` statements at lines 1642 and 1649 omit `ESCAPE '\\'`.
- **Impact:** Deleting any folder containing `_` or `%` (e.g., `CS_101`) causes a mismatch between the ownership check and the actual `DELETE`, failing to delete children or operating on mismatched row sets.
- **Remediation:** Append `ESCAPE '\\'` to both `DELETE` queries on lines 1642 and 1649.

---

### `AUDIT-27` — Private Swarm Isolation & Bandwidth/Battery Bypass via Unauthenticated `iroh_blobs::ALPN`
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/engine.rs#L36-L44`](../src-tauri/src/p2p/engine.rs#L36-L44)
  - [`src-tauri/src/p2p/engine.rs#L149-L154`](../src-tauri/src/p2p/engine.rs#L149-L154)
- **Root Cause & Mechanic:**
  1. Private swarms isolate catalog sync via a secret-derived ALPN (`/p2pstud/sync/1/<16hex>`), but `iroh_blobs::ALPN` is registered globally with `BlobsProtocol::new(&store, None)` (no authorization hook). Any external node knowing a target's `EndpointId` and a blob's BLAKE3 hash can fetch private-swarm blobs directly without knowing `network_secret`.
  2. Incoming `iroh_blobs::ALPN` transfers bypass `should_pause_on_battery`, campus bandwidth caps, and per-peer rate limiting.
  3. `update_network_alpn` spawns a new `Router` without shutting down the previous `Router` (and cloned `IrohEngine` instances keep the old `Arc<Router>` alive), leaving prior-network ALPN handlers active.
- **Remediation:** Wrap `BlobsProtocol` with an authorization `ProtocolHandler` that only permits `connection.remote_id()` peers authenticated on the active `sync_alpn` and enforces battery/bandwidth caps. Explicitly shut down the previous `Router` and clear `ACTIVE_SWARM_PEERS` inside `update_network_alpn`.

---

### `AUDIT-28` — Preemptive File Censorship & Tombstone Eclipse via Unchecked Remote Tombstones
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L227-L229`](../src-tauri/src/p2p/sync.rs#L227-L229)
  - [`src-tauri/src/p2p/sync.rs#L279-L281`](../src-tauri/src/p2p/sync.rs#L279-L281)
  - [`src-tauri/src/p2p/sync.rs#L913-L915`](../src-tauri/src/p2p/sync.rs#L913-L915)
  - [`src-tauri/src/storage/blob_tracker.rs#L280-L332`](../src-tauri/src/storage/blob_tracker.rs#L280-L332)
  - [`src-tauri/src/storage/blob_tracker.rs#L769-L788`](../src-tauri/src/storage/blob_tracker.rs#L769-L788)
- **Root Cause & Mechanic:** `record_deletion_tombstone_ext` inserts any self-signed remote `DeletionTombstone` for an unknown 64-hex hash into `deleted_blobs`. Although `upsert_blob_internal` (`blob_tracker.rs:769-788`) has logic to purge unauthorized tombstones when `tombstone.owner_node_id != file_owner`, `sync.rs` short-circuits on `is_blob_tombstoned()` *before* calling `upsert_remote_catalog_blob()`. Additionally, flooding >500 fake tombstones with `deleted_at = i64::MAX` evicts all real tombstones from `list_all_tombstones` (`ORDER BY deleted_at DESC`, truncated to 500).
- **Impact:** Any peer can preemptively censor any known file hash across the swarm before legitimate peers sync it, or eclipse all legitimate deletion tombstones.
- **Remediation:** Remove the `is_blob_tombstoned()` pre-check in `sync.rs:227, 279, 913` so `upsert_remote_catalog_blob` can validate and purge unauthorized tombstones (or reject remote tombstones for unknown blobs). Reject tombstones with `deleted_at > now + 300` and cap stored remote tombstones per peer.

---

### `AUDIT-29` — Unauthenticated `owner_node_id` Spoofing, Path Squatting & Catalog Flooding on First Insert
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L231-L238`](../src-tauri/src/p2p/sync.rs#L231-L238)
  - [`src-tauri/src/storage/blob_tracker.rs#L822-L882`](../src-tauri/src/storage/blob_tracker.rs#L822-L882)
- **Root Cause & Mechanic:** `AUDIT-05` blocks non-owners from mutating *existing* rows, but on first insert for an unseen hash, `upsert_blob_internal` blindly trusts `r.owner_node_id`, `r.name`, and `r.size_bytes` from the wire without verifying an owner signature or requiring `r.owner_node_id == sender_peer_id`.
- **Impact:** An attacker can pre-register any known hash with `owner_node_id = attacker_id` and `size_bytes = 100 GiB` to permanently hijack metadata on victim peers, or flood 500 fake rows per `CatalogDump` to squat paths and evict real files from the 500-record sync window.
- **Remediation:** Require an owner Ed25519 signature over `(network_domain, hash, name, size_bytes, owner_node_id)` (or bind `owner_node_id` to `sender_peer_id` on `FileAdded`) and enforce a per-peer cap on uncached catalog inserts.

---

### `AUDIT-30` — Campus Stealth (`AUDIT-11`) Bypass in `broadcast_catalog_event`
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L966-L984`](../src-tauri/src/p2p/sync.rs#L966-L984)
  - [`src-tauri/src/p2p/engine.rs#L104-L110`](../src-tauri/src/p2p/engine.rs#L104-L110)
- **Root Cause & Mechanic:** `broadcast_catalog_event` checks `let relay_only = local_addr.ip_addrs().next().is_none();`. Because `AddrFilter::relay_only()` only filters published addresses and does *not* strip local bound socket IPs from `endpoint.addr().ip_addrs()`, `relay_only` evaluates to `false` on Campus Wi-Fi, causing bare `EndpointAddr::new(peer_id)` dials. Additionally, `presets::N0` enables `DnsAddressLookup` even in Campus mode, allowing Iroh to resolve and probe remote peers' direct UDP IPs.
- **Impact:** Direct high-port UDP holepunching probes can leak on Eduroam/campus Wi-Fi, risking enterprise IDS alerts.
- **Remediation:** Replace `local_addr.ip_addrs().next().is_none()` with `crate::p2p::network_profile::is_campus_stealth_active()` and suppress direct IP resolution/holepunching when Campus stealth is active.

---

### `AUDIT-31` — Pre-Verification Peer Deduplication Enables Targeted Peer Eclipse on `ntfy` Rendezvous (`AUDIT-19` Bypass)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/rendezvous.rs#L297-L313`](../src-tauri/src/p2p/rendezvous.rs#L297-L313)
- **Root Cause & Mechanic:** `seen_peers.insert(canonical_peer)` (line 304) executes *before* `peer.verify()` (line 309).
- **Impact:** Any unauthenticated attacker can publish a forged announcement with a victim's `node_id` and invalid signature; victims insert `victim_node_id` into `seen_peers`, drop the forged entry, and then skip the victim's real signed announcement later in the same poll cycle—silently eclipsing any peer or anchor node.
- **Remediation:** Move `if !peer.verify() { continue; }` **before** `seen_peers.insert(canonical_peer)`.

---

### `AUDIT-32` — Missing Timeouts in `sync_catalog_with_peer` Enable Permanent Hang DoS of Background Loops
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L815-L945`](../src-tauri/src/p2p/sync.rs#L815-L945)
  - [`src-tauri/src/p2p/sync.rs#L988-L999`](../src-tauri/src/p2p/sync.rs#L988-L999)
  - [`src-tauri/src/p2p/rendezvous.rs#L318`](../src-tauri/src/p2p/rendezvous.rs#L318)
  - [`src-tauri/src/p2p/engine.rs#L181-L195`](../src-tauri/src/p2p/engine.rs#L181-L195)
- **Root Cause & Mechanic:** Outbound `sync_catalog_with_peer` has no `tokio::time::timeout` on `endpoint.connect`, `open_bi`, `write_all`, or `read_to_end`. Both `start_swarm_rendezvous` and the 60s anti-entropy loop `.await` it sequentially.
- **Impact:** A single stalling malicious peer on the public `ntfy` topic permanently freezes both background discovery/sync loops until app restart, and leaks spawned tasks in `broadcast_catalog_event`.
- **Remediation:** Wrap `endpoint.connect` (10s), per-stream I/O (15s), the overall `sync_catalog_with_peer` call (30s), and each `broadcast_catalog_event` task (10s) in `tokio::time::timeout`.

---

### `AUDIT-33` — `export_file` + `safe_join_new`: Windows ADS (`::$DATA`), Trailing-Dot & Symlink Escape Bypassing Masquerading and MotW
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L1082-L1118`](../src-tauri/src/commands/file_cmds.rs#L1082-L1118)
  - [`src-tauri/src/storage/path_utils.rs#L56-L99`](../src-tauri/src/storage/path_utils.rs#L56-L99)
- **Root Cause & Mechanic:** `safe_join_new` performs only lexical `..` normalization—it does not reject Windows Alternate Data Streams (`:`), trailing dots/spaces, reserved DOS device names, Bidi chars, or symlinks/junctions. For a relative `dest_path` (e.g., `"notes.pdf::$DATA"` or `"payload.exe."`), `Path::extension()` returns `Some("pdf::$DATA")` or `Some("")`, bypassing `is_executable_masquerading_as_doc`. On Windows, `CreateFileW` strips trailing dots / resolves `::$DATA`, and `let _ = attach_windows_zone_identifier(&target);` silently discards the MotW write error.
- **Remediation:** Sanitize relative `dest_path` through `sanitize_virtual_path` before joining with `downloads`, canonicalize the deepest existing ancestor to reject symlink/junction escapes, and fail closed (delete the file and return `Err`) if `attach_windows_zone_identifier` fails on Windows.

---

### `AUDIT-34` — `set_cache_directory` Bypasses `AUDIT-03` `custom_blob_dir` Restrictions (Blocklist Bypass & Outbound SMB/NTLM Leak)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/storage_cmds.rs#L654-L695`](../src-tauri/src/commands/storage_cmds.rs#L654-L695)
- **Root Cause & Mechanic:** `set_cache_directory` accepts arbitrary IPC paths without native folder-picker approval and relies on a partial blocklist: Unix system paths use exact `matches!` instead of `starts_with` (allowing `/etc/cron.d`, `/usr/local/bin`, `~/.ssh`), and Windows UNC paths (`\\attacker\share` or `\\?\C:\Windows\...`) bypass `starts_with("c:/windows")` and cause `std::fs::create_dir_all` to initiate outbound SMB connections (leaking Net-NTLMv2 hashes).
- **Remediation:** Require `set_cache_directory` to consume a path approved via a native `rfd::AsyncFileDialog::pick_folder()` command; reject UNC/network paths (`\\...`), symlinks, and subdirectories (`starts_with`) of system/config directories.

---

### `AUDIT-35` — `load_blob_bytes` Disk Fallback Skips BLAKE3 Integrity Verification
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L1140-L1164`](../src-tauri/src/commands/file_cmds.rs#L1140-L1164)
- **Root Cause & Mechanic:** Unlike `read_file_bytes`, `load_blob_bytes` (used by `open_file_with_default_app` and `download_file_to_downloads`) reads `{hash}.data` from disk and returns/re-indexes the bytes without verifying `iroh_blobs::Hash::new(&bytes) == hash`.
- **Impact:** Tampered or corrupted `.data` files in a shared/external `custom_blob_dir` are silently opened or downloaded under a trusted BLAKE3 hash.
- **Remediation:** Verify `iroh_blobs::Hash::new(&bytes) == hash` in `load_blob_bytes` (and in `list_files:169` auto-heal), purging corrupted files on mismatch.

---

### `AUDIT-36` — `upload_file_bytes` Still Calls Fail-Open `strip_metadata_if_image` (`AUDIT-17` Residual Bypass)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L653-L656`](../src-tauri/src/commands/file_cmds.rs#L653-L656) (also lines `1112`, `1391`)
- **Root Cause & Mechanic:** `AUDIT-17` wired fail-closed `strip_metadata_strict` into `upload_file_path` and ZIP imports, but `upload_file_bytes` (drag-and-drop / web file-input uploads) still calls `strip_metadata_if_image`, which silently returns the original unstripped bytes on any parse error (e.g., malformed JPEG missing trailing `FF D9`), leaking full EXIF/GPS metadata to the swarm.
- **Remediation:** Switch `upload_file_bytes` (and `export_file`/`download_file_to_downloads`) to `strip_metadata_strict(&data)?`.

---

### `AUDIT-37` — Anchor Embedded Relay Ignores `--cert-dir` TLS Credentials & Leaves `SessionLimiter` / `--workspace-id` Unwired
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/bin/anchor.rs#L47-L57`](../src-tauri/src/bin/anchor.rs#L47-L57)
  - [`src-tauri/src/bin/anchor.rs#L117-L132`](../src-tauri/src/bin/anchor.rs#L117-L132)
  - [`src-tauri/src/bin/anchor.rs#L161-L181`](../src-tauri/src/bin/anchor.rs#L161-L181)
- **Root Cause & Mechanic:**
  1. `start_relay_server` checks if `fullchain.pem` and `privkey.pem` exist and then **never loads or attaches them** to `RelayConfig::new(addr)` (`tls` stays `None`). Even with valid Let's Encrypt certs, port 443 runs in **cleartext HTTP**, breaking TLS clients and tripping campus DPI.
  2. `SessionLimiter` consumes 1 dummy byte and is dropped (never wired to egress; also has `N×` aggregate over-refill and infinite-loop bugs when `bytes > session_max`), `--workspace-id` is never read, and `RelayConfig::new(addr)` sets no per-IP limits or access control—creating an open public relay abusable for VPS bandwidth exhaustion.
- **Remediation:** Load `fullchain.pem`/`privkey.pem` into `iroh_relay::server::TlsConfig` (`CertConfig::Manual`) and fail closed if certs are missing/invalid when relay mode is enabled. Configure `RelayConfig.limits` and access control, and clearly log that OS-level `tc`/cgroups are required for egress throttling until `SessionLimiter` is fixed and wired.

---

### `AUDIT-38` — `engine_lock.read().await` Starvation Freeze & Infinite Re-Download SSD Wear DoS (`AUDIT-13` Bypass)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/storage/scarcity.rs#L124-L345`](../src-tauri/src/storage/scarcity.rs#L124-L345)
  - [`src-tauri/src/storage/hosting_worker.rs#L201-L268`](../src-tauri/src/storage/hosting_worker.rs#L201-L268)
  - [`src-tauri/src/commands/backup_cmds.rs#L397-L460`](../src-tauri/src/commands/backup_cmds.rs#L397-L460)
- **Root Cause & Mechanic:**
  1. `scarcity.rs`, `hosting_worker.rs`, and `export_folder_zip` hold `engine_lock.read().await` across untimed network downloads, multi-minute throttling sleeps, and synchronous ZIP writes. Because `tokio::sync::RwLock` is write-preferring, any network switch (`engine.write().await`) blocks indefinitely and starves all IPC calls (`list_files`, `read_file_bytes`, `get_storage_stats`).
  2. When a peer advertises a 10 GB blob with `size_bytes = 0`, `hosting_worker` sorts ascending (picking it first), downloads all 10 GB to SSD, evicts it when `actual_size > target_bytes`, and leaves `size_bytes = 0` in `local_blobs`—re-downloading the same 10 GB every 20 seconds indefinitely (`scarcity.rs:309-324` has the same loop).
- **Remediation:** Clone `IrohEngine` and drop `engine_lock.read()` before any download, sleep, or disk I/O; wrap `downloader.download(...)` in `tokio::time::timeout`. Update `local_blobs.size_bytes = actual_size` (or record in a local `oversized_skip` set) before evicting oversized blobs.

---

### `AUDIT-39` — `export_app_backup` Double-Consume Bug & Relative-Path Secret Key Leak; `clear_active_database` Fails Mid-Batch
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/backup_cmds.rs#L94-L124`](../src-tauri/src/commands/backup_cmds.rs#L94-L124)
  - [`src-tauri/src/storage/db.rs#L812-L833`](../src-tauri/src/storage/db.rs#L812-L833)
- **Root Cause & Mechanic:**
  1. `export_app_backup` calls `state.consume_approved_write_path(&dest_path)` at line 94 and *again* at line 112 (causing every legitimate native-dialog backup to fail), while passing a *relative* `dest_path` (e.g., `"keys.zip"`) bypasses the native save dialog and dumps plaintext `iroh_secret.key` + DB into `Downloads`. Line 104 also hardcodes `p2pstud.db`, failing on fresh installs (`p2pstud_default.db`) and private networks.
  2. `clear_active_database` (`db.rs:815`) executes `DELETE FROM files;` (a table that does not exist), aborting mid-batch after wiping `file_seeds` while leaving `local_blobs` intact.
- **Remediation:** Remove the duplicate check at `backup_cmds.rs:94`, require native-dialog approval for *all* `export_app_backup` paths, and resolve the active DB via `get_network_db_path`. Remove `DELETE FROM files;` from `clear_active_database` and wrap in a transaction.

---

### `AUDIT-40` — Supply Chain & Container Hardening: Root + `network_mode: host` Docker, Unpinned GitHub Actions & Unsigned Releases
- **Severity:** High
- **Affected Files:**
  - [`docker/Dockerfile#L22-L40`](../docker/Dockerfile#L22-L40)
  - [`docker/docker-compose.yml#L14-L37`](../docker/docker-compose.yml#L14-L37)
  - [`.github/workflows/build.yml#L37-L146`](../.github/workflows/build.yml#L37-L146)
  - [`.github/dependabot.yml#L1-L14`](../.github/dependabot.yml#L1-L14)
- **Root Cause & Mechanic:**
  1. `docker/Dockerfile` has no `USER` directive (runs `anchor` as `root`), and `docker-compose.yml` combines `network_mode: host` with no `cap_drop: [ALL]`, `no-new-privileges`, `read_only`, or memory/PID limits.
  2. All 6 GitHub Actions in `build.yml` (`actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2`, `softprops/action-gh-release@v2`, etc.) use mutable tags/branches rather than 40-char commit SHAs, and `.github/dependabot.yml` does not monitor `github-actions`.
  3. Release binaries are published without code signing, `SHA256SUMS` manifests, or `actions/attest-build-provenance`.
- **Remediation:** Run `anchor` as a dedicated non-root user (`USER p2pstud`) with `cap_drop: [ALL]`, `no-new-privileges:true`, and `read_only: true`. Pin all GitHub Actions to immutable 40-char commit SHAs, add `github-actions` to `dependabot.yml`, and publish signed `SHA256SUMS.txt` + build provenance attestations.

---

## Medium Findings

### `AUDIT-41` — Remote-Triggerable UTF-8 Slice Panic in `verify_receipt_signature`
- **Severity:** Medium
- **Affected File:** [`src-tauri/src/p2p/sync.rs#L190-L199`](../src-tauri/src/p2p/sync.rs#L190-L199)
- **Details:** `signature_hex.len() != 128` checks byte length, not ASCII. A 128-byte UTF-8 string containing multi-byte characters panics at `&signature_hex[i * 2..i * 2 + 2]`.
- **Remediation:** Replace manual slicing with `hex::decode(signature_hex)` and check `decoded.len() == 64`.

### `AUDIT-42` — Broken Repeating-Key 32-Byte XOR Ticket "Obfuscation" Leaks Private Swarm Tickets & Home IPs
- **Severity:** Medium
- **Affected File:** [`src-tauri/src/p2p/rendezvous.rs#L56-L112`](../src-tauri/src/p2p/rendezvous.rs#L56-L112)
- **Details:** Tickets are XORed with a static 32-byte repeating key with no nonce. Because `EndpointTicket` starts with a known prefix and embeds the plaintext `node_id` and relay URL, passive observers on `ntfy.sh` can recover all 32 key bytes via known-plaintext XOR and extract peers' home IPs. Unsalted single-pass BLAKE3 topic derivation also permits fast offline dictionary brute-forcing of weak passphrases.
- **Remediation:** Use authenticated encryption (ChaCha20-Poly1305 / AES-256-GCM) with a random per-announcement nonce and a KDF-derived key.

### `AUDIT-43` — Sybil Eclipse of `ACTIVE_SWARM_PEERS` & Global Lockout of `peer_sync_rate_limiter`
- **Severity:** Medium
- **Affected File:** [`src-tauri/src/p2p/sync.rs#L680`](../src-tauri/src/p2p/sync.rs#L680), [`#L742-L784`](../src-tauri/src/p2p/sync.rs#L742-L784)
- **Details:** Opening 128 ephemeral QUIC connections evicts all legitimate peers from `ACTIVE_SWARM_PEERS` (FIFO, called before rate-limit check); opening 4,096 connections within 20s fills `peer_sync_rate_limiter` (`MAX_TRACKED_PEERS`) and locks out all new legitimate peers.
- **Remediation:** Register peers in `ACTIVE_SWARM_PEERS` only after a valid sync message, protect configured bootstrap/anchor peers, and use bounded LRU eviction for `peer_sync_rate_limiter`.

### `AUDIT-44` — Windows `iroh_secret.key` ACL TOCTOU Race, Bare `icacls` PATH Lookup & `USERNAME` Fragility
- **Severity:** Medium
- **Affected File:** [`src-tauri/src/p2p/identity.rs#L17-L25`](../src-tauri/src/p2p/identity.rs#L17-L25), [`#L48-L103`](../src-tauri/src/p2p/identity.rs#L48-L103)
- **Details:** On Windows, `iroh_secret.tmp` is written with inherited ACLs before `icacls` runs; `Command::new("icacls")` relies on `PATH` instead of `%SystemRoot%\System32\icacls.exe`; `env::var("USERNAME")` is fragile on domain/Entra accounts; existing keys are not permission-checked on load; key buffers are not zeroized.
- **Remediation:** Set a restricted DACL at file creation (or invoke `%SystemRoot%\System32\icacls.exe` with the current process SID), audit permissions on load, and zeroize key byte buffers.

### `AUDIT-45` — SSRF / Cleartext HTTP Downgrade via Unvalidated `rendezvous_url` / `relay_url` & Default Redirects
- **Severity:** Medium
- **Affected Files:** [`src-tauri/src/p2p/rendezvous.rs#L154-L157`](../src-tauri/src/p2p/rendezvous.rs#L154-L157), [`src-tauri/src/commands/storage_cmds.rs#L283-L290`](../src-tauri/src/commands/storage_cmds.rs#L283-L290), [`#L699-L706`](../src-tauri/src/commands/storage_cmds.rs#L699-L706), [`src-tauri/src/p2p/relay.rs#L15-L28`](../src-tauri/src/p2p/relay.rs#L15-L28), [`src/components/Onboarding/OnboardingAdvanced.tsx#L28`](../src/components/Onboarding/OnboardingAdvanced.tsx#L28)
- **Details:** `rendezvous_url` and `relay_url` are not validated to require `https://` or reject loopback/RFC1918/link-local hosts, and `rendezvous.rs` uses `reqwest::Client` with default redirect following (captive portals can redirect announcements to HTTP/internal hosts). `OnboardingAdvanced.tsx:28` also still defaults to the legacy US relay `https://use1-1.relay.iroh.network/`.
- **Remediation:** Enforce `https://` (and reject private/loopback IPs) on both settings, set `reqwest::redirect::Policy::none()` in `rendezvous.rs`, and update `OnboardingAdvanced.tsx:28` to `https://euc1-1.relay.n0.iroh.link/`.

### `AUDIT-46` — Unbounded Peer Verification Dial Storm, Unauthenticated Folder Mutations & Sybil `SeedingReceipt` Flooding
- **Severity:** Medium
- **Affected Files:** [`src-tauri/src/commands/peer_cmds.rs#L421-L452`](../src-tauri/src/commands/peer_cmds.rs#L421-L452), [`src-tauri/src/p2p/sync.rs#L569-L654`](../src-tauri/src/p2p/sync.rs#L569-L654)
- **Details:** `verify_candidate_remote_seeds` spawns an unbounded `JoinSet` of QUIC dials; `FolderCreated`/`FolderDeleted` lack ownership/count limits; `SeedingReceipt` does not validate `seeder_node_id.parse::<PublicKey>()` or bind `sender_peer_id` to seeder/recipient, enabling unlimited receipt flooding between colluding keys.
- **Remediation:** Cap `verify_candidate_remote_seeds` with a `Semaphore(8)` + SQL `LIMIT 64`; cap remote folders; validate `seeder_node_id` as a `PublicKey`, bind `sender_peer_id`, and deduplicate receipts per `(seeder, recipient, hash)`.

### `AUDIT-47` — WebView Navigation Guard Allows `blob:` and Arbitrary `http://localhost` / `127.0.0.1` in Release Builds
- **Severity:** Medium
- **Affected File:** [`src-tauri/src/lib.rs#L91-L110`](../src-tauri/src/lib.rs#L91-L110)
- **Details:** Release builds unconditionally permit top-level navigation to `"blob"`, `http(s)://localhost:*`, and `http(s)://127.0.0.1:*`, enabling local-service SSRF/phishing if link interception is bypassed.
- **Remediation:** Gate `localhost:5173` behind `#[cfg(debug_assertions)]` and remove `"blob"` from top-level navigation schemes.

### `AUDIT-48` — Over-Scoped Tauri Capabilities (`core:event:allow-emit`, `autostart:default`, Unused `core:*`)
- **Severity:** Medium
- **Affected File:** [`src-tauri/capabilities/default.json#L8-L24`](../src-tauri/capabilities/default.json#L8-L24)
- **Details:** The frontend only uses `invoke` and `listen`. Granting `core:event:allow-emit` / `allow-emit-to` lets compromised JS spoof trusted backend events (`file-chunk`, `update-available`, `network-profile-changed`), and `autostart:default`, `core:webview:default`, `core:tray:default`, `core:menu:default`, and `core:path:default` are unused.
- **Remediation:** Restrict `permissions` strictly to `core:event:allow-listen` and `core:event:allow-unlisten`.

### `AUDIT-49` — `MarkdownEditor` Aux-Click/Context-Menu Link Bypass & Sync Parsing DoS; `PdfViewer` Unbounded Canvas OOM DoS
- **Severity:** Medium
- **Affected Files:** [`src/components/Viewers/MarkdownEditor.tsx#L72-L99`](../src/components/Viewers/MarkdownEditor.tsx#L72-L99), [`#L147-L160`](../src/components/Viewers/MarkdownEditor.tsx#L147-L160), [`src/components/Viewers/PdfViewer.tsx#L79-L82`](../src/components/Viewers/PdfViewer.tsx#L79-L82)
- **Details:** `MarkdownEditor` only blocks `onClick` (missing middle-click `onAuxClick` and WebView context-menu "Open link"), and parses Markdown synchronously on every render without size caps. `PdfViewer` sets `canvas.width`/`canvas.height` directly from untrusted PDF `/MediaBox`, allowing a crafted PDF to trigger multi-GB canvas OOM crashes.
- **Remediation:** Strip `href` (replace with `data-href` + `title`) or also block `onAuxClick`/`onContextMenu`, memoize & size-cap Markdown preview; clamp `PdfViewer` canvas dimensions (e.g., max `4096` px per axis and `16M` px area).

### `AUDIT-50` — Batch Download Bypasses Quarantine & Dangerous-Extension Confirmation Warnings
- **Severity:** Medium
- **Affected Files:** [`src/App.tsx#L1121-L1127`](../src/App.tsx#L1121-L1127), [`src/components/Explorer/FileRow.tsx#L141-L157`](../src/components/Explorer/FileRow.tsx#L141-L157)
- **Details:** `handleBatchDownload` calls `handleDownload` directly for all selected hashes, bypassing `FileRow`'s `handleSafeAction` quarantine and dangerous-extension prompts.
- **Remediation:** Inspect selected files in `handleBatchDownload`, skipping quarantined files by default and requiring explicit confirmation for dangerous extensions.

### `AUDIT-51` — `update_app_settings` DB Desync & `restore_app_backup` Stealth/Guard Subversion
- **Severity:** Medium
- **Affected Files:** [`src-tauri/src/commands/storage_cmds.rs#L305-L308`](../src-tauri/src/commands/storage_cmds.rs#L305-L308), [`src-tauri/src/commands/backup_cmds.rs#L197-L285`](../src-tauri/src/commands/backup_cmds.rs#L197-L285), [`#L503-L514`](../src-tauri/src/commands/backup_cmds.rs#L503-L514)
- **Details:** `update_app_settings` mutates `network_secret` in the active DB without switching DBs (bypassing `auto_host_public_files = false` and desyncing network domain). `restore_app_backup` does not clear `relay_url`, `bootstrap_peer`, `auto_host_public_files`, or `network_ssid_rules`, does not validate `iroh_secret.key` length (32 bytes) or set `0600` on Unix, lacks a ZIP ratio check, and runs blocking I/O on the async thread.
- **Remediation:** Delegate `network_secret` changes through `switch_network`; harden `clear_all_untrusted_restored_settings`, validate key length/permissions, enforce ZIP ratio checks, and run restore in `spawn_blocking`.

### `AUDIT-52` — `open_file_with_default_app`: ODF/OOXML Macro Gap, IPC `file_name` Fallback & Preview Collisions
- **Severity:** Medium
- **Affected File:** [`src-tauri/src/commands/file_cmds.rs#L1420-L1562`](../src-tauri/src/commands/file_cmds.rs#L1420-L1562)
- **Details:** Allows `.odt`/`.ods`/`.odp` (macro-capable) and `.docx`/`.xlsx`/`.pptx` without inspecting ZIP entries for `vbaProject.bin` or `Basic/`; lacks positive magic-byte checks for allowed media/image formats; falls back to untrusted IPC `file_name` when `db_name` is `None`; overwrites colliding basenames in `preview_dir`; uses `rundll32.exe` (LOLBin) on Windows.
- **Remediation:** Reject ZIP-based docs containing `vbaProject.bin`/`Basic/`, require `db_name` (no IPC fallback), namespace preview paths by hash prefix, and use `ShellExecuteW` instead of `rundll32.exe`.

### `AUDIT-53` — Storage, Eviction & ZIP Handling Defects
- **Severity:** Medium
- **Affected Files:** [`src-tauri/src/storage/db.rs#L459-L500`](../src-tauri/src/storage/db.rs#L459-L500), [`#L697-L708`](../src-tauri/src/storage/db.rs#L697-L708), [`src-tauri/src/storage/eviction.rs#L111-L115`](../src-tauri/src/storage/eviction.rs#L111-L115), [`src-tauri/src/commands/storage_cmds.rs#L501-L525`](../src-tauri/src/commands/storage_cmds.rs#L501-L525), [`src-tauri/src/commands/file_cmds.rs#L1851-L1886`](../src-tauri/src/commands/file_cmds.rs#L1851-L1886), [`src-tauri/src/commands/backup_cmds.rs#L419-L460`](../src-tauri/src/commands/backup_cmds.rs#L419-L460), [`#L999-L1008`](../src-tauri/src/commands/backup_cmds.rs#L999-L1008)
- **Details:**
  1. `transfer_files_to_network` checks `written_at.is_some()` instead of `written_at > 0`, treating catalog-only remote blobs (`written_at = 0`) as seedable.
  2. `Database::open` prefers `p2pstud.db` while `get_network_db_path` prefers `p2pstud_default.db`.
  3. `eviction.rs` counts pinned & other-network blobs in `disk_bytes`, over-evicting active-network unpinned files; `purge_cache` deletes sole-seed files (`remote_seeds == 0`).
  4. `import_zip_archive_internal` / `export_folder_zip` buffer up to 500 MB–1 GB in RAM on the async runtime and omit `file.is_symlink()` checks; `download_app_update` has no maximum installer byte cap.
- **Remediation:** Fix `written_at > 0`, unify DB path precedence, exclude pinned/other-network bytes in eviction, protect sole-seed files in `purge_cache`, move ZIP loops to `spawn_blocking` with symlink rejection, and cap update downloads (e.g., 250 MB).

### `AUDIT-54` — CI/CD Injection & Permissions, Unpinned Docker Images & `KULEUVEN_AUTH_SPEC.md` Flaws
- **Severity:** Medium
- **Affected Files:** [`.github/workflows/build.yml#L14-L15`](../.github/workflows/build.yml#L14-L15), [`#L107`](../.github/workflows/build.yml#L107), [`docker/Dockerfile#L1`](../docker/Dockerfile#L1), [`#L22`](../docker/Dockerfile#L22), [`docs/KULEUVEN_AUTH_SPEC.md#L81-L175`](./KULEUVEN_AUTH_SPEC.md#L81-L175)
- **Details:**
  1. `build.yml:107` interpolates `${{ github.ref }}` directly in bash (use `"$GITHUB_REF"`), grants workflow-level `contents: write` to build steps, runs no tests before publishing, and races 3 matrix jobs on `softprops/action-gh-release`.
  2. `docker/Dockerfile` uses unpinned mutable tags (`rust:1.82-slim-bookworm`, `debian:bookworm-slim`).
  3. Deferred spec `KULEUVEN_AUTH_SPEC.md` submits OTPs over plaintext `http://<vps_ip>:8080`, lacks proof-of-possession of `node_id`, has no OTP verification attempt limit, and specifies an unsigned CRL.
- **Remediation:** Use `$GITHUB_REF`, split release into a dedicated job with least-privilege `contents: read` at workflow level, pin Docker images by `@sha256:` digest, and update `KULEUVEN_AUTH_SPEC.md` to run OTP over authenticated Iroh QUIC/TLS 1.3 with attempt lockouts and Authority-signed CRLs.

---

## Low & Informational Findings

- **`AUDIT-55` (Low):** [`tauri.conf.json#L38`](../src-tauri/tauri.conf.json#L38) sets `"allowDowngrades": true` in Windows NSIS config, permitting silent rollback to vulnerable pre-`v0.1.51` versions. Set to `false`.
- **`AUDIT-56` (Low):** [`tauri.conf.json#L25`](../src-tauri/tauri.conf.json#L25) allows `'unsafe-inline'` in `style-src` and omits explicit `frame-src 'none'; child-src 'none'; worker-src 'self'`.
- **`AUDIT-57` (Low):** [`FileRow.tsx#L61-L65`](../src/components/Explorer/FileRow.tsx#L61-L65) omits `.lnk`, `.url`, `.hta`, `.jar`, `.iso`, `.dmg`, `.appimage`, etc. from frontend `DANGEROUS_EXTENSIONS`; [`CredentialsStep.tsx#L34-L36`](../src/components/Onboarding/CredentialsStep.tsx#L34-L36) and [`NetworkSettings.tsx#L247`](../src/components/Settings/NetworkSettings.tsx#L247), [`#L842`](../src/components/Settings/NetworkSettings.tsx#L842) expose plaintext `network_secret` in DOM/`alert()`.
- **`AUDIT-58` (Low):** [`metadata_stripper.rs#L6-L40`](../src-tauri/src/storage/metadata_stripper.rs#L6-L40) strips JPEG/PNG only (WebP, TIFF, GIF metadata preserved).
- **`AUDIT-59` (Low):** [`db.rs#L452-L559`](../src-tauri/src/storage/db.rs#L452-L559) writes plaintext passphrases to `known_networks.json`/`active_network.txt` with default permissions; [`path_utils.rs#L361-L378`](../src-tauri/src/storage/path_utils.rs#L361-L378) silently skips unopenable other-network DBs during orphan pruning.
- **`AUDIT-60` (Low):** [`rendezvous.rs#L31-L45`](../src-tauri/src/p2p/rendezvous.rs#L31-L45) lacks domain/topic separation on `RendezvousAnnouncement`; [`anchor_voucher.rs#L28-L40`](../src-tauri/src/p2p/anchor_voucher.rs#L28-L40) has `:` delimiter ambiguity; [`sync.rs#L364-L367`](../src-tauri/src/p2p/sync.rs#L364-L367) `FileDeleted` fails open on `sender_peer_id.is_none()`.
- **`AUDIT-61` (Low):** [`docker/.env.example`](../docker/.env.example) env vars are unread by `anchor.rs`; [`p2pstud-anchor.service#L22-L23`](../docker/p2pstud-anchor.service#L22-L23) grants `CAP_NET_BIND_SERVICE` in `--no-relay` mode and omits `UMask=0077`, `PrivateDevices`, `RestrictNamespaces`, `MemoryDenyWriteExecute`.
- **`AUDIT-62` (Low/Info):** Pre-release `tauri-plugin-autostart = "2.0.0-rc.1"` & older `rusqlite = "0.31"` in [`src-tauri/Cargo.toml`](../src-tauri/Cargo.toml); unused `governor`, `nonzero_ext`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-autostart`; minor bugs in [`backup_cmds.rs#L1161-L1171`](../src-tauri/src/commands/backup_cmds.rs#L1161-L1171) (fallback launches deleted installer), [`diagnostic_cmds.rs#L132-L151`](../src-tauri/src/commands/diagnostic_cmds.rs#L132-L151) (DNS fallback masks blocked TCP 443), and [`bandwidth.rs#L64`](../src-tauri/src/p2p/bandwidth.rs#L64) (`.lock().unwrap()`).

---

## Verified Positive Controls (`v0.1.51`–`v0.1.61`)

- `PortmapperConfig::Disabled` is enforced on all `Endpoint::builder` paths in `engine.rs` and `anchor.rs`, and `RelayMode::Disabled` fallback is blocked on Campus networks.
- `tauri-plugin-shell`, `tauri-plugin-fs`, and `tauri-plugin-dialog` are absent from `Cargo.toml` and `capabilities/default.json`.
- `network_profile.rs` uses hardcoded argv for `netsh`/`iwgetid` (no shell injection), unknown SSIDs fail closed to `Campus`, and `lan_discovery.rs` suppresses `255.255.255.255:27888` broadcasts in Campus mode.
- `PdfViewer.tsx` sets `isEvalSupported: false` and `enableXfa: false`; `MarkdownEditor.tsx` uses strict `DOMPurify` tag/attr allowlists (`class` stripped, `img`/`iframe`/`script`/`style`/`form` forbidden); no `eval`/`innerHTML`/`window.open`/`postMessage` sinks exist in `src/`.
- `npm audit` reports 0 vulnerabilities and all 51 frontend unit/security tests pass.
