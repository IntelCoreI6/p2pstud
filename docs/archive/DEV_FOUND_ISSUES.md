# DEV_FOUND_ISSUES.md — Resolved Issues Log (Archived)

## Issues & Resolutions (Version 0.1.47 – 0.1.48)

### 1. Download only went to cache; no Downloads folder or external viewer
- **Fix:** Added native IPC commands `download_file_to_downloads`, `pick_file_save_dialog`, and `open_file_with_default_app` in `src-tauri/src/commands/file_cmds.rs` (registered in `lib.rs`). The file context menu now exposes **Save to Downloads Folder**, **Save As…**, and **Open with System Viewer** (`src/components/Explorer/FileRow.tsx`).
- **Behavior:** Downloads are fetched on demand from known peers when not cached, written to the OS Downloads folder with collision-safe names, and marked locally present.

### 2. Quick filters need a flattened list of all favorites
- **Fix:** `src/App.tsx` gained `showAllFavorites`, which flattens every starred file across all folders; `src/components/Explorer/FileTree.tsx` exposes it as the **All Favorites** quick filter with an empty-state hint.

### 3. File selection sometimes highlighted rows that were not actually selected
- **Fix:** Row highlighting now derives only from the checkbox selection set (`isSelected={activeSelected.includes(...)}` in `FileTree.tsx`). Navigating folders/breadcrumbs clears the selection, and catalog refreshes prune hashes that no longer exist.

### 4. Large files briefly showed “No PDF data provided”
- **Fix:** `PdfViewer` accepts `isLoading` and renders “Loading PDF from the swarm…” while the chunked read is in flight. `App.tsx` sets `pdfLoading` around `readFileBytes`, so the error only appears after a completed empty/failed read.

### 5. Folder deletion could remove other users’ files
- **Fix:** `delete_virtual_folder_recursive` performs an atomic pre-check and refuses the entire operation if any contained row is owned by another node (`src-tauri/src/storage/blob_tracker.rs`). The UI warns before calling the backend (`App.tsx`).
- **Test:** `recursive_folder_delete_rejects_foreign_owned_files` asserts both the refusal and that nothing was deleted.

### 6. “Staged installer ready” shown after installing, and old updates not cleaned
- **Fix:** `check_and_stage_app_update` only treats an installer as pending while `update_target_version` is strictly newer than the running build; otherwise it clears `update_pending`, `update_installer_path`, and `update_installer_hash`. `cleanup_stale_update_artifacts` runs at startup, and `download_app_update` prunes previous artifacts. Windows installer scripts now delete the setup executable after applying it.

### 7. Settings menu not intuitive; Network & Swarm tab extremely large
- **Fix:** Main settings tabs are now icon cards with descriptions. `NetworkSettings.tsx` is split into **Overview & Campus**, **Peers & Identity**, **Workspaces**, and **Security & Relay**. The duplicated bandwidth/battery card was removed; those controls live in the dedicated **Bandwidth & Battery** tab.

### 8. Connection Doctor auto-ran, gave no unverified-network warning, and 3/4 checks failed
- **Fix:** The doctor only runs when the user clicks the button (`ConnectionDoctor.tsx`). It shows an unverified-network notice and marks only relay/TCP 443 as required. LAN discovery, direct UDP, and swarm peers are informational and display **Unavailable** rather than **Blocked** when a campus firewall filters them; relay sync still works (`src-tauri/src/commands/diagnostic_cmds.rs`).

### 9. No intermediate battery mode for single-seed files
- **Fix:** Added `battery_mode` with three values: `pause`, `eco`, `normal` (`src-tauri/src/commands/storage_cmds.rs`, `src-tauri/src/p2p/network_profile.rs`). Eco mode skips general auto-fill, keeps scarcity replication alive for single-seed files, processes one file at a time, waits at least 90 seconds between attempts, and caps throughput at 128 KB/s (`src-tauri/src/storage/scarcity.rs`). UI: radio selector in `src/components/Settings/BandwidthSettings.tsx`.

**Verification (v0.1.48):** `cargo clippy -p p2pstud-tauri --all-targets -- -D warnings` clean; `cargo test -p p2pstud-tauri` = 55 lib + 2 anchor tests passing; `npm run build` passes; `npm run test -- --run` = 7 files / 40 tests passing.

---

## Issues & Resolutions (Version 0.1.30)

### 1. Automated Swarm Discovery, Relay Infrastructure Modernization & Peer Visibility
- **Issue:** Peers were unable to discover or connect to each other automatically via the swarm rendezvous system. Furthermore, even when manually entering another peer's Node ID, connection attempts failed, and peers with 0 files uploaded did not appear in peer counts or connection listings.
- **Root Causes:**
  1. **Dead Legacy Relay Domain:** Default relay was pointing to `euw1-1.relay.iroh.network`, a discontinued Iroh 0.x relay infrastructure domain that does not resolve or accept connections for modern Iroh 1.4 nodes.
  2. **Relay-Only Address Publishing:** `Endpoint::builder(presets::N0)` defaults `AddrFilter` to `relay_only()`, which withheld direct LAN and public IP candidates from DNS and pkarr publishing, preventing peer-to-peer connection whenever relay traversal was delayed or unreachable.
  3. **Single Bi-Stream Termination in CatalogSyncHandler:** `CatalogSyncHandler::accept` accepted only one bi-stream and exited. In the catalog synchronization flow, `sync_catalog_with_peer` opens two sequential streams (`NodeAnnounce` followed by `CatalogDump`). The second stream failed with stream reset / disconnection.
  4. **NodeAnnounce Node ID Reflection Bug:** When answering a `NodeAnnounce`, `sync.rs` echoed back the caller's node ID instead of the receiver's node ID (`my_id = sender_peer_id`), corrupting the receiver identity in peer tracking.
  5. **Empty Workspace Peer Invisibility:** `list_peers`, `get_connection_status`, and `get_active_peer_count` queried only `file_seeds`. Newly connected peers that had not yet uploaded or shared files were excluded, reporting 0 active peers and a disconnected status despite active QUIC connections.
  6. **Bare NodeId Dialing Without Relay Hint:** When connecting to a peer using only a bare Node ID or an address lacking relay metadata, the dialer failed if pkarr lookup had not propagated.
- **Fix:**
  - `src-tauri/src/p2p/relay.rs`: Migrated default and Western Europe relay URL to official Iroh 1.4 endpoint `https://euc1-1.relay.n0.iroh.link/`. Standardized unconfigured relay mode to `RelayMode::Default` (Number 0 anycast global relay map).
  - `src-tauri/src/p2p/engine.rs`: Configured `.addr_filter(iroh::endpoint_info::AddrFilter::unfiltered())` on `Endpoint::builder` so direct IP addresses are announced alongside relay URLs. Added background periodic re-sync loop across all active peers.
  - `src-tauri/src/p2p/sync.rs`: Refactored `CatalogSyncHandler::accept` to continuously accept bi-streams with `while let Ok((send, recv)) = connection.accept_bi().await` and spawn concurrent stream handlers; corrected `NodeAnnounce` response to return `our_node_id`; added `get_active_peer_ids()`.
  - `src-tauri/src/commands/peer_cmds.rs` & `storage_cmds.rs`: Updated `list_peers` and `get_connection_status` queries to union `file_seeds` with `peer_versions` and in-memory active endpoints; augmented bare NodeId dials with active endpoint relay URLs or `EU_RELAY_URL` fallback.
  - `src-tauri/src/storage/db.rs`: Added Migration 0016 updating legacy `euw1-1.relay.iroh.network` URLs to `https://euc1-1.relay.n0.iroh.link/`.
  - `src-tauri/src/commands/diagnostic_cmds.rs` & `storage_cmds.rs`: Updated TCP port 443 probes to `euc1-1.relay.n0.iroh.link:443`.
  - Updated integration test suite in `tests/integration.rs` to verify full two-node catalog sync, version exchange, and database persistence under Iroh 1.4.

---

## Issues & Resolutions (Version 0.1.29)

### 1. Foreground Updater Execution & Download Progress Feedback
- **Issue:** Software updater failed to execute or appeared completely inactive when triggered from the application.
- **Root Causes:**
  1. **Mutually Exclusive Win32 Process Creation Flags:** `install_app_update` spawned `powershell.exe` combining `CREATE_NO_WINDOW (0x08000000)` and `DETACHED_PROCESS (0x00000008)`, which is invalid under Win32 `CreateProcessW` (`ERROR_INVALID_PARAMETER`).
  2. **Silent Flag (`/S`) Suppressed Setup GUI:** Invoking NSIS with `/S` hid the setup window and progress dialog.
  3. **Monolithic Download Without Progress:** `download_app_update` fetched the 15+ MB package via `resp.bytes().await` without chunk streaming.
  4. **Window Close-to-Tray Swallowing Updates:** `lib.rs` hid the window on `CloseRequested`, preventing the exit confirmation modal from showing when an update was pending.
- **Fix:**
  - `src-tauri/src/commands/backup_cmds.rs`: Replaced `CREATE_NO_WINDOW | DETACHED_PROCESS` with `CREATE_NEW_CONSOLE (0x00000010)`, streamed installer downloads with `resp.chunk().await` emitting `update-download-progress`, and added `has_staged_installer` to `UpdateInfo`.
  - `src-tauri/src/lib.rs`: Updated `WindowEvent::CloseRequested` to emit `app-quit-requested`.
  - `src/App.tsx` & `src/components/Settings/BackupSettings.tsx`: Added real-time download progress bar and "Launch Installer (Foreground)" action.
  - Upgraded `zip` crate to `9.4.1` in `src-tauri/Cargo.toml` and removed duplicate `/src-tauri` from `.github/dependabot.yml`.

---

## Issues & Resolutions (Version 0.1.28)

### 1. Zero-Domain Light VPS Anchor Defaults
- **Issue:** Headless anchor node container and service configurations defaulted to requiring domain TLS certificates (`/etc/letsencrypt/live/...`), causing deployments on bare-IP VPS instances to fail on startup.
- **Fix:**
  - `docker/Dockerfile`: Defaulted `CMD` to `["--data-dir", "/var/lib/p2pstud", "--no-relay"]`.
  - `docker/docker-compose.yml`: Defaulted `command` to `--data-dir /var/lib/p2pstud --no-relay` with public Iroh EU relay fallback (< 40 MB RAM, 0 domain/cert requirements).
  - `docker/p2pstud-anchor.service`: Updated service definition to run storage-only anchor by default.
  - `README.md` & `docker/.env.example`: Documented zero-domain light VPS setup vs. optional custom domain relay mode.

---

## Issues & Resolutions (Version 0.1.27)

### 1. Anchor Connection Discoverability in Network Settings
- **Issue:** Users running a headless anchor node had no clear guidance on where to add the anchor in the UI.
- **Fix:**
  - `src/components/Settings/NetworkSettings.tsx`: Updated card header to "Connect Remote Peer / Anchor Node", updated helper copy to explain automatic `bootstrap_peer` persistence, updated placeholder to include `node_id@ip:port`, and changed button text to "Add Peer / Anchor to Swarm".

---

## Issues & Resolutions (Version 0.1.25)

### 1. Comprehensive Security Audit Remediations & Clippy Zero-Warnings (VULN-01 to VULN-14)
- **Issue:** Exhaustive security audit revealed 14 vulnerabilities (VULN-01 to VULN-14) across update execution, voting integrity, rendezvous DoS defense, quarantine Sybil attacks, and eviction deadlock, alongside 14 Clippy compiler warnings with `-D warnings`.
- **Root Causes & Remediations:**
  1. **VULN-01 (Unsigned Auto-Updater):** Added SHA-256 hash manifest verification and path traversal confinement before spawning downloaded installer executables.
  2. **VULN-02 (CatalogDump Consensus Subversion):** Enforced cryptographic signature and owner verification on all keep/delete community votes injected via `CatalogDump` and `FileAdded`.
  3. **VULN-03 (Quarantine Sybil Attack):** Added 7-day minimum node age and 30-day receipt proof thresholds to emergency quarantine reporting to prevent ephemeral Sybil censorship.
  4. **VULN-04 (HTTPS Rendezvous Spoofing / Dial Amplification):** Wrapped rendezvous ticket broadcasts in Ed25519 signatures and ticket masking.
  5. **VULN-05 (Low-Entropy Email Hash):** Upgraded `docs/KULEUVEN_AUTH_SPEC.md` from BLAKE3 email hashing to memory-hard Argon2id (`m=16MB`) with campus pepper and rate limiting.
  6. **VULN-06 (Eviction Loop Deadlock):** Removed premature unconditional `break` in `src-tauri/src/storage/eviction.rs`, resolving `clippy::never_loop` and ensuring cache drains from 90% down to 80%.
  7. **VULN-07 (Unscoped File Export):** Enforced canonicalization and `safe_join` path sanitization in `export_file`.
  8. **VULN-08 to VULN-14:** Fixed unescaped SQLite search patterns, zip-bomb compression ratio checks, UDP probe bounds, runtime passphrase ALPN sync, owner-only secret key permissions (`0o600`), and SQLite lock handling during backup restore.
- **Result:** `cargo clippy --workspace -- -D warnings` passed (0 errors, 0 warnings); `cargo test --workspace` passed (49/49 tests).

---

## Issues & Resolutions (Version 0.1.24)

### 1. Redb Database Lock Conflict & "Iroh engine not yet started"
- **Issue:** Node ID displayed in the UI, but Swarm Discovery reported `"Iroh engine not yet started"` and ticket generation hung on `"Generating ticket..."`.
- **Root Cause:** `lib.rs` preloaded `BlobStore::load(&blob_dir)` into `state.store` concurrently with `IrohEngine::start(&data_dir, db)`, which also called `BlobStore::load(&blob_dir)`. Redb enforces exclusive locks on `blobs.db`, causing `DatabaseAlreadyOpen` and keeping `state.engine` permanently `None`.
- **Fix:**
  - `src-tauri/src/p2p/engine.rs`: Added `IrohEngine::load_store(&blob_dir)` and passed the single preloaded `BlobStore` into `IrohEngine::start`, eliminating redb lock contention.
  - `src-tauri/src/commands/peer_cmds.rs`: Updated `get_node_ticket` and `get_node_addr` to asynchronously await engine readiness (up to 3.75s).
  - `src/components/Settings/NetworkSettings.tsx`: Subscribed to `iroh-node-ready` to immediately refresh ticket and rendezvous info.

---

## Issues & Resolutions (Version 0.1.23)

### 1. Iroh Engine Crash on Legacy redb v2 Index (`migration from redb v2 no longer supported`)
- **Issue:** P2P engine failed to start on existing installations after upgrading `iroh-blobs` to `0.104` (`redb v3`).
- **Fix:**
  - `src-tauri/src/p2p/engine.rs`: Added automatic recovery that backs up legacy `blobs.db` to `blobs.db.v2.bak` and initializes a fresh `redb v3` index while preserving all existing `.data` and `.obao4` course files intact.

### 2. Silent In-Place Updater Process Lock & Hanging Restarts
- **Issue:** Clicking "Update & Restart Now" left `p2pstud.exe` running and locked, causing NSIS `/S` to fail with `ERROR_SHARING_VIOLATION`.
- **Fix:**
  - `src-tauri/src/commands/backup_cmds.rs`: Updated detached PowerShell updater script to terminate the old process ID before invoking NSIS `/S`, followed by `std::process::exit(0)`.
  - `src/App.tsx`: Added `isUpdatingNow` spinner state and stage indicators.

---

## Issues & Resolutions (Version 0.1.22)

### 1. Swarm Rendezvous Startup Timing & Adaptive Discovery Speed
- **Issue:** Clicking "Discover Peers Now" immediately after launch returned `"Iroh engine not yet started"`; rendezvous polled at a static 20s interval.
- **Fix:**
  - `src-tauri/src/commands/peer_cmds.rs`: `trigger_swarm_discovery` awaits engine readiness for up to 5 seconds.
  - `src-tauri/src/p2p/rendezvous.rs`: Implemented adaptive automated swarm discovery — 15s when `peer_count == 0`, relaxing to 60s when `peer_count > 0`.
  - `src/components/Settings/NetworkSettings.tsx`: Fixed status banner styling for engine initialization notices.

---

## Issues & Resolutions (Version 0.1.21)

### 1. KU Leuven ICTS Campus Security Trigger & Intrusion Detection
- **Issue:** Campus IDS flagged `Type malware: BitTorrent distribution and connections to malware IPs` on `10.45.219.240`.
- **Root Cause:**
  1. `diagnostic_cmds.rs` sent a UDP probe to `8.8.8.8:12345` (NetBus trojan backdoor port).
  2. Iroh `Portmapper` was enabled by default, broadcasting UPnP SSDP (`239.255.255.250:1900`) and NAT-PMP (`224.0.0.1:5351`), which campus firewalls classify as BitTorrent heuristics.
  3. Campus SSID pattern detection missed university SSID variations (`kuleuven`, `kotnet`, `student`).
- **Fix:**
  - `src-tauri/src/commands/diagnostic_cmds.rs`: Replaced port `12345` with standard DNS port 53 (`1.1.1.1:53`).
  - `src-tauri/src/p2p/engine.rs`: Enforced `.portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)`.
  - `src-tauri/src/p2p/network_profile.rs`: Added automatic substring detection for `kuleuven`, `campus`, `eduroam`, `kotnet`, `student`, and `associatie`.

### 2. Streamlined In-App Updating & Silent Upgrades
- **Issue:** `lib.rs` emitted a hardcoded mock `0.2.0` update event; manual NSIS runs prompted to uninstall first.
- **Fix:**
  - `src-tauri/src/commands/backup_cmds.rs` & `lib.rs`: Wired real `check_and_stage_app_update(&Database)` on startup.
  - `src/App.tsx`: Added one-click **"Update & Restart Now"** button in the update toast.

---

## Issues & Resolutions (Version 0.1.20)

### 1. GitHub API Rate-Limit Resilience (Updater Fallback)
- **Issue:** Shared campus/coworking IPs exhausted GitHub's 60 req/hr unauthenticated `api.github.com` limit (HTTP 403).
- **Fix:**
  - `src-tauri/src/commands/backup_cmds.rs`: Added automatic fallback to `https://github.com/warior456/p2pstud/releases/latest` HTTP redirect (`302 Found -> /releases/tag/v...`), which has no API rate limit.

---

## Issues & Resolutions (Version 0.1.19)

### 1. Automated HTTPS Swarm Rendezvous (Zero-Config Peer Discovery)
- **Issue:** Peers on client-isolated campus/coworking Wi-Fi could not discover each other via mDNS or DHT.
- **Fix:**
  - Implemented `src-tauri/src/p2p/rendezvous.rs` deriving a deterministic 24-hex BLAKE3 topic from the Swarm Passphrase, publishing/polling `EndpointTicket` over HTTPS port 443, and auto-connecting + syncing catalogs.
  - Added `trigger_swarm_discovery` and `get_rendezvous_topic` IPC commands and UI card in `NetworkSettings.tsx`.

---

## Issues & Resolutions (Version 0.1.18)

### 1. Connect Peer Parameter Mapping Fix
- **Issue:** Frontend invoked `connect_peer` with `nodeAddrOrTicket` while Rust expected `node_id`.
- **Fix:** Updated `connect_peer` in `src-tauri/src/commands/peer_cmds.rs` to accept both `node_id` and `node_addr_or_ticket`, and updated `NetworkSettings.tsx`.

---

## Issues & Resolutions (Version 0.1.17)

### 1. Seamless In-Place Application Auto-Updating
- **Issue:** `.msi` matched before `.exe` and interactive NSIS prompted to uninstall previous versions.
- **Fix:**
  - `src-tauri/tauri.conf.json`: Removed `"msi"` from `bundle.targets`; added `allowDowngrades: true` and `nsis.installMode: "currentUser"`.
  - `src-tauri/src/commands/backup_cmds.rs`: Strictly prioritized `-setup.exe` assets and added detached PowerShell runner waiting for parent PID exit before running NSIS.

---

## Issues & Resolutions (Version 0.1.16)

### 1. Offline Mode, 3GB Cache Visibility & Offline File Viewing
- **Issue:** Offline cached files were marked `cloud_only` and failed to open when `IrohEngine::start` had not completed.
- **Fix:** Preloaded `FsStore` in `AppState` on boot (100% offline), updated `list_files` and `read_file_bytes` to read directly from local store first, and added `RelayMode::Disabled` fallback + retry loop.

### 2. Node Identity & Ownership Recognition When Offline
- **Issue:** `get_node_id` failed when engine was offline, breaking `You (Owner)` badges.
- **Fix:** Updated `get_node_id` in `peer_cmds.rs` to fall back to reading the persistent Ed25519 key from `data_dir/iroh_secret`.

---

## Issues & Resolutions (Version 0.1.15)

### 1. Swarm Connection Reachability & Western Europe (EU) Relay Standard
- **Fix:** Added Migration 0015 resetting stale relay URLs, added real TCP 443 probe in `get_connection_status`, and verified n0 relay ToS (E2E encrypted, zero payload inspection).

### 2. Streamlined Shutdown vs Sole-Seed Warning Popup
- **Fix:** Removed `force_quit` tray item; tray Quit and header Power button quit directly if sole seeds == 0, or show the warning modal if sole seeds > 0.

### 3. Windows `[X]` Button Restored to Minimize to Tray
- **Fix:** Restored `api.prevent_close()` + `window.hide()` on `WindowEvent::CloseRequested`.

### 4. Connection Doctor Diagnostics
- **Fix:** Returned `DoctorReport` directly from `run_connection_doctor` and rendered failed tests clearly instead of leaving them `Queued`.

### 5. Visible Database Delete / Clear Actions in Settings
- **Fix:** Added `clear_active_database` IPC command and `[Clear Database]` / `[Delete Database]` buttons in `NetworkSettings.tsx`.

---

## Issues & Resolutions (Version 0.1.14)

### 1. Close Application / Exit Warning & System Tray Popup
- **Fix:** Wired `app-quit-requested` event from tray menu and header Power button to the 3-choice quit modal (Cancel, Minimize to Tray, Quit).

### 2. Large `./target` Size (18 GB)
- **Fix:** Stripped 3rd-party dependency debuginfo in root `Cargo.toml` and added `npm run clean:target` (`scripts/prune-target.mjs`).

### 3. Network Connection Detection & Offline Banner
- **Fix:** Added `get_connection_status` IPC command, `useConnectionStatus.ts`, and `OfflineBanner.tsx` with functional Retry button.

### 4. Settings Network Secret Resetting While Typing
- **Fix:** Separated one-time static settings load from the 3-second dynamic connection polling interval in `NetworkSettings.tsx`.

### 5. Multi-Network Database Isolation & Cross-Network File Transfer
- **Fix:** Implemented per-network SQLite DB files (`p2pstud_net_{hash}.db`), `switch_network`, `list_network_databases`, `delete_network_database`, and `transfer_files_to_network` (strict seed-only rule).
