# Security Audit Report — `p2pstud` (`v0.1.58`)

- **Baseline Version:** `v0.1.58`
- **Audit Mode:** Read-only code audit across all four attack surfaces (P2P/Sync/Storage, Filesystem/MotW/ZIP/Metadata, Tauri IPC/Updater/WebView, Campus Stealth/Anti-IDS)
- **Status:** All 21 findings remediated — Critical & High (`AUDIT-01`–`AUDIT-11`) in **Public Safety Iteration 8 (`v0.1.59`)** and Medium & Low (`AUDIT-12`–`AUDIT-21`) in **Public Safety Iteration 9 (`v0.1.60`)**.

---

## Executive Summary

| Severity | Count | Finding IDs |
|---|---|---|
| **Critical** | 3 | `AUDIT-01`, `AUDIT-02`, `AUDIT-03` |
| **High** | 8 | `AUDIT-04`, `AUDIT-05`, `AUDIT-06`, `AUDIT-07`, `AUDIT-08`, `AUDIT-09`, `AUDIT-10`, `AUDIT-11` |
| **Medium** | 8 | `AUDIT-12`, `AUDIT-13`, `AUDIT-14`, `AUDIT-15`, `AUDIT-16`, `AUDIT-17`, `AUDIT-18`, `AUDIT-19` |
| **Low** | 2 | `AUDIT-20`, `AUDIT-21` |
| **Total** | **21** | |

---

## Remediation Checklist

### Critical
- [x] `AUDIT-01` — Remote arbitrary blob/file deletion via unvalidated `DeletionTombstone.hash` path traversal *(fixed in `v0.1.59`)*
- [x] `AUDIT-02` — Trailing-dot / trailing-space bypass of extension, masquerading & MotW guards on Windows *(fixed in `v0.1.59`)*
- [x] `AUDIT-03` — Updater arbitrary binary execution & macOS `sh -c` command injection via `set_setting` / backup restore *(fixed in `v0.1.59`)*

### High
- [x] `AUDIT-04` — Single-peer unlimited vote, quarantine & rating multiplication via uncanonicalized `voter_node_id` *(fixed in `v0.1.59`)*
- [x] `AUDIT-05` — Unauthorized file rename, size corruption, filename hijacking & ownership claim via `CatalogDump` / `FileAdded` *(fixed in `v0.1.59`)*
- [x] `AUDIT-06` — Unauthenticated `FolderDeleted` (SQL `LIKE` wildcard wipe), `FolderCreated`, `FileSeeded`, and `NodeAnnounce` poisoning *(fixed in `v0.1.59`)*
- [x] `AUDIT-07` — Unbounded rate-limiter / peer-list growth, ephemeral-key bypass & pre-truncation deserialization DoS *(fixed in `v0.1.59`)*
- [x] `AUDIT-08` — Incomplete extension denylist & masquerading gaps in `open_file_with_default_app` *(fixed in `v0.1.59`)*
- [x] `AUDIT-09` — Unscoped arbitrary filesystem read/write in custom IPC commands *(fixed in `v0.1.59`)*
- [x] `AUDIT-10` — `anchor.rs` omits `PortmapperConfig::Disabled` (UPnP / NAT-PMP multicast leak) *(fixed in `v0.1.59`)*
- [x] `AUDIT-11` — Direct UDP / IP leaks in Campus mode (`reconnect_swarm`, bare `EndpointId` dials & `RelayMode::Disabled` fallback) *(fixed in `v0.1.59`)*

### Medium
- [x] `AUDIT-12` — Network transition & unknown-SSID fail-open bypasses of Campus Stealth *(fixed in `v0.1.60`)*
- [x] `AUDIT-13` — Untrusted catalog `size_bytes` bypasses auto-hosting quota, SSD write budget & causes OOM *(fixed in `v0.1.60`)*
- [x] `AUDIT-14` — Unintercepted `<a href>` navigation & Tailwind CSS class injection in `MarkdownEditor.tsx` *(fixed in `v0.1.60`)*
- [x] `AUDIT-15` — ZIP bomb ratio bypass on spoofed/sub-10MB entries & `export_folder_zip` Zip-Slip sanitizer bypass *(fixed in `v0.1.60`)*
- [x] `AUDIT-16` — Windows MotW (`Zone.Identifier`) omitted on `export_folder_zip` & silent write failures *(fixed in `v0.1.59`–`v0.1.60`)*
- [x] `AUDIT-17` — EXIF / privacy metadata leaks in `add_file`, `upload_file_path` & multi-scan / post-EOI JPEGs *(fixed in `v0.1.60`)*
- [x] `AUDIT-18` — Cross-network tombstone/receipt replay & `SeedingReceipt` self-dealing / unlimited replay *(fixed in `v0.1.60`)*
- [x] `AUDIT-19` — Rendezvous unbounded HTTP read, eclipse, ticket/`NodeId` mismatch & LAN discovery blocking *(fixed in `v0.1.60`)*

### Low
- [x] `AUDIT-20` — Unused high-privilege plugins registered & wildcard window capability scope *(fixed in `v0.1.60`)*
- [x] `AUDIT-21` — Staged `AnchorVoucher::verify` lacks trusted-issuer & network binding *(fixed in `v0.1.60`)*

---

## Critical Findings

### `AUDIT-01` — Remote Arbitrary Blob/File Deletion via Unvalidated `DeletionTombstone.hash` Path Traversal
- **Severity:** Critical
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L382-L404`](../src-tauri/src/p2p/sync.rs#L382-L404)
  - [`src-tauri/src/storage/blob_tracker.rs#L230-L287`](../src-tauri/src/storage/blob_tracker.rs#L230-L287)
  - [`src-tauri/src/storage/path_utils.rs#L274-L283`](../src-tauri/src/storage/path_utils.rs#L274-L283)
  - [`src-tauri/src/commands/file_cmds.rs#L217-L230`](../src-tauri/src/commands/file_cmds.rs#L217-L230)
- **Root Cause & Mechanic:** Neither `CatalogSyncHandler` (`FileDeletedTombstone`/`TombstoneDump`), `record_deletion_tombstone_ext`, `block_blob`, nor `delete_blob_files_from_disk` validates that `hash` is a 64-character hex BLAKE3 digest. An untrusted peer can sign a `DeletionTombstone` with its own Ed25519 key (`tombstone.verify()` passes) using a relative or traversal `hash` (e.g., `./<victim_hash>` or `../../target`). Because `get_blob(db, &tombstone.hash)` returns `Ok(None)`, the owner check at `blob_tracker.rs:244-256` is skipped, and `delete_blob_files_from_disk` executes `std::fs::remove_file` on `data_dir.join(format!("{hash}.{ext}"))` and `blob_dir.join(format!("{hash}.{ext}"))` for `.data`, `.obao4`, `.sizes4`, `.bitfield` — bypassing both ownership and pinned immunity. Additionally, `blob_tracker.rs:245` skips the owner check when `existing.owner_node_id` is `None` and never checks `is_pinned`.
- **Defensive Fix:** Enforce strict 64-char hex validation (`is_valid_blob_hash` / `Hash::from_str`) inside `delete_blob_files_from_disk`, `block_blob`, and `record_deletion_tombstone_ext`, and resolve target paths through `safe_join`. For `!is_local_origin`, reject remote tombstones when `existing.owner_node_id.is_none()` or when the blob is locally pinned, and do not call `delete_blob_files_from_disk` for unknown hashes.

---

### `AUDIT-02` — Trailing-Dot / Trailing-Space Bypass of Extension, Masquerading & MotW Guards on Windows
- **Severity:** Critical
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L1343-L1357`](../src-tauri/src/commands/file_cmds.rs#L1343-L1357)
  - [`src-tauri/src/commands/file_cmds.rs#L1451-L1560`](../src-tauri/src/commands/file_cmds.rs#L1451-L1560)
  - [`src-tauri/src/storage/path_utils.rs#L148-L163`](../src-tauri/src/storage/path_utils.rs#L148-L163)
- **Root Cause & Mechanic:** `sanitize_virtual_path` does not strip trailing dots and returns the untrimmed `parts.join("/")` at line 162; `safe_file_name` likewise preserves trailing dots (and Bidi `Cf` characters, since `c.is_control()` only matches Unicode `Cc`). For a filename ending in a dot (e.g., `payload.exe.`), `Path::extension()` returns `Some("")`, so `is_dangerous_file_extension` and `is_executable_masquerading_as_doc` both return `false`. On Windows, `std::fs::write` (`CreateFileW`) silently strips trailing dots/spaces to create `payload.exe`, `attach_windows_zone_identifier` fails silently on `payload.exe.:Zone.Identifier`, and `rundll32.exe url.dll,FileProtocolHandler` executes `payload.exe`.
- **Defensive Fix:** In both `sanitize_virtual_path` and `safe_file_name`, iteratively strip trailing dots and whitespace (`trim_end_matches(|c: char| c == '.' || c.is_whitespace())`) and `BIDI_CONTROL_CHARS` on every path segment before validation, and return the normalized segments.

---

### `AUDIT-03` — Updater Arbitrary Binary Execution & macOS `sh -c` Command Injection via `set_setting` / Backup Restore
- **Severity:** Critical
- **Affected Files:**
  - [`src-tauri/src/commands/storage_cmds.rs#L572-L580`](../src-tauri/src/commands/storage_cmds.rs#L572-L580)
  - [`src-tauri/src/commands/backup_cmds.rs#L152-L254`](../src-tauri/src/commands/backup_cmds.rs#L152-L254)
  - [`src-tauri/src/commands/backup_cmds.rs#L453-L480`](../src-tauri/src/commands/backup_cmds.rs#L453-L480)
  - [`src-tauri/src/commands/backup_cmds.rs#L812-L1178`](../src-tauri/src/commands/backup_cmds.rs#L812-L1178)
- **Root Cause & Mechanic:**
  1. `set_setting(key, value)` allows the WebView to write arbitrary keys in `app_settings`, and `restore_app_backup` copies an untrusted `p2pstud.db` wholesale without clearing updater/storage keys (`update_download_url`, `update_asset_name`, `update_installer_path`, `update_installer_hash`, `custom_blob_dir`).
  2. `validate_update_download_url` permits any `https://github.com/*` or `*.githubusercontent.com/*` URL (not pinned to `/warior456/p2pstud/releases/download/`), follows redirects without re-checking hosts, and `download_app_update` only self-hashes bytes rather than verifying a cryptographic release signature.
  3. On macOS (`backup_cmds.rs:1136-1143`), `installer_path_str` is interpolated unescaped inside single quotes in `sh -c "hdiutil attach -nobrowse '{0}' ..."`, while `sanitize_update_asset_name` permits single quotes `'`, and the macOS/Linux branches pass uncanonicalized paths with a fixed `/tmp/p2pstud_mount` mountpoint.
- **Defensive Fix:** Restrict `get_setting`/`set_setting` to an explicit allowlist of non-sensitive UI keys; clear all `update_*` and `custom_blob_dir` settings in `restore_app_backup`; pin `validate_update_download_url` (and a custom redirect policy) to `https://github.com/warior456/p2pstud/releases/download/` with embedded Ed25519 signature verification; remove `sh -c` on macOS in favor of direct `Command::new(...).arg(...)` calls with `canonical_installer` and a `tempfile::TempDir` mountpoint.

---

## High Findings

### `AUDIT-04` — Single-Peer Unlimited Vote, Quarantine & Rating Multiplication via Uncanonicalized `voter_node_id`
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L216-L227`](../src-tauri/src/p2p/sync.rs#L216-L227)
  - [`src-tauri/src/p2p/sync.rs#L413-L480`](../src-tauri/src/p2p/sync.rs#L413-L480)
  - [`src-tauri/src/p2p/sync.rs#L529-L549`](../src-tauri/src/p2p/sync.rs#L529-L549)
  - [`src-tauri/src/storage/db.rs#L253-L263`](../src-tauri/src/storage/db.rs#L253-L263)
  - [`src-tauri/src/storage/blob_tracker.rs#L503-L576`](../src-tauri/src/storage/blob_tracker.rs#L503-L576)
- **Root Cause & Mechanic:** `sync.rs` authorizes incoming votes/ratings/quarantine reports with `is_matching_node_id(sender_peer_id, &voter_node_id)` (which trims whitespace and compares case-insensitively and across base32/hex encodings), but then passes the **raw wire string** `&voter_node_id` / `&reporter_node_id` to SQLite, where `PRIMARY KEY (hash, voter_node_id)` is case- and whitespace-sensitive. One authenticated peer can send multiple case/whitespace variants of its own ID to insert unlimited distinct votes — trivially reaching the 86% delete quorum, quarantining even pinned files (`report_dangerous` does not check `is_pinned`), or clearing quarantine on malicious files via `+1` ratings.
- **Defensive Fix:** Always pass the canonical authenticated `sender_peer_id` (never the wire-supplied string) into `cast_delete_vote`, `remove_delete_vote`, `cast_keep_vote`, `remove_keep_vote`, `rate_file`, and `report_dangerous`, and normalize via `to_canonical_node_id()` inside those storage functions as defense-in-depth.

---

### `AUDIT-05` — Unauthorized File Rename, Size Corruption, Filename Hijacking & Ownership Claim via `CatalogDump` / `FileAdded`
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L208-L215`](../src-tauri/src/p2p/sync.rs#L208-L215)
  - [`src-tauri/src/p2p/sync.rs#L259-L331`](../src-tauri/src/p2p/sync.rs#L259-L331)
  - [`src-tauri/src/storage/blob_tracker.rs#L770-L782`](../src-tauri/src/storage/blob_tracker.rs#L770-L782)
- **Root Cause & Mechanic:** `upsert_blob_internal` updates `name`, `size_bytes`, and `COALESCE(local_blobs.owner_node_id, excluded.owner_node_id)` on `ON CONFLICT(hash)` without checking whether `sender_peer_id` owns the existing blob. Any peer can rename any blob (bypassing `FileMoved`'s owner check), inflate `size_bytes` (up to 100 GiB) to trigger premature LRU eviction, or claim `owner_node_id` on legacy `NULL`-owner blobs. Additionally, `FileAdded` conflict resolution (`sync.rs:272-298`) trusts the remote peer's `catalog_first_seen_at`, so sending `Some(0)` displaces an existing local file's path.
- **Defensive Fix:** On `ON CONFLICT(hash)` for remote sync writes, preserve existing `name`, `size_bytes`, and `owner_node_id` unless the sender is authenticated as the existing non-null owner. In `FileAdded`, rename the incoming conflicting entry rather than displacing an existing local path based on an untrusted timestamp.

---

### `AUDIT-06` — Unauthenticated `FolderDeleted` (with SQL `LIKE` Wildcard Wipe), `FolderCreated`, `FileSeeded`, and `NodeAnnounce` Poisoning
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L348-L350`](../src-tauri/src/p2p/sync.rs#L348-L350)
  - [`src-tauri/src/p2p/sync.rs#L513-L520`](../src-tauri/src/p2p/sync.rs#L513-L520)
  - [`src-tauri/src/p2p/sync.rs#L597-L612`](../src-tauri/src/p2p/sync.rs#L597-L612)
  - [`src-tauri/src/storage/blob_tracker.rs#L1376-L1444`](../src-tauri/src/storage/blob_tracker.rs#L1376-L1444)
- **Root Cause & Mechanic:**
  1. `FolderDeleted` calls `delete_virtual_folder_cascade` without `check_folder_empty`, and `delete_virtual_folder_cascade` / `check_folder_empty` bind `format!("{clean}/%")` to SQL `LIKE` without escaping `%` and `_` — allowing any peer to send `path: "%"` to wipe virtual folders.
  2. `FolderCreated` omits `sanitize_virtual_path`, permitting RTLO/Bidi characters and `..` segments in `virtual_folders`.
  3. `FileSeeded`/`FileUnseeded` do not validate `is_valid_blob_hash` or bind `seeder_node_id` to `sender_peer_id`, allowing peers to forge/erase seed counts.
  4. `NodeAnnounce` does not bind `node_id` to `sender_peer_id`, allowing a single peer to flood `peer_versions`, poison median version calculations, and inflate `get_active_peer_count`.
- **Defensive Fix:** Sanitize `FolderCreated` with `sanitize_virtual_path`; escape `\`, `%`, `_` with `ESCAPE '\'` in all folder `LIKE` queries and enforce `check_folder_empty`; bind `FileSeeded`/`FileUnseeded` and `NodeAnnounce` to canonical `sender_peer_id` with hash/version validation.

---

### `AUDIT-07` — Unbounded Rate-Limiter / Peer-List Growth, Ephemeral-Key Bypass & Pre-Truncation Deserialization DoS
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/p2p/sync.rs#L199-L248`](../src-tauri/src/p2p/sync.rs#L199-L248)
  - [`src-tauri/src/p2p/sync.rs#L393-L403`](../src-tauri/src/p2p/sync.rs#L393-L403)
  - [`src-tauri/src/p2p/sync.rs#L629-L684`](../src-tauri/src/p2p/sync.rs#L629-L684)
  - [`src-tauri/src/p2p/sync.rs#L768-L779`](../src-tauri/src/p2p/sync.rs#L768-L779)
- **Root Cause & Mechanic:** `PEER_SYNC_RATE_LIMITER` never evicts entries and has no global cap; `ACTIVE_SWARM_PEERS` grows unboundedly and fans out outbound dials in `broadcast_catalog_event`. `CatalogSyncHandler::accept` spawns unbounded tasks with `recv.read_to_end(2 MiB)` and no read timeout, fails open on poisoned mutex (`sync.rs:670`), and deserializes full 2 MiB JSON payloads *before* truncating `remote_records`/`remote_tombstones` (and never caps per-record vote vectors or outbound `CatalogDump`/`TombstoneDump` replies).
- **Defensive Fix:** Add a global concurrency `Semaphore`, per-stream read/write timeouts, fail-closed mutex handling, bounded TTL eviction on `PEER_SYNC_RATE_LIMITER` and `ACTIVE_SWARM_PEERS`, per-record vote caps, and caps on outbound dump responses.

---

### `AUDIT-08` — Incomplete Extension Denylist & Masquerading Gaps in `open_file_with_default_app`
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L1451-L1580`](../src-tauri/src/commands/file_cmds.rs#L1451-L1580)
- **Root Cause & Mechanic:** `BLOCKED_EXTENSIONS` omits dangerous handlers across platforms (`.url`, `.chm`, `.xll`, `.msc`, `.application`, `.appref-ms`, `.diagcab`, `.search-ms`, `.mht`/`.mhtml`, `.doc`/`.xls`/`.ppt`/`.rtf`, macOS `.command`/`.app`/`.dmg`/`.pkg`/`.webloc`, Linux `.desktop`/`.sh`/`.AppImage`) and allows extensionless files. `is_executable_masquerading_as_doc` checks only `MZ`/ELF/Mach-O, missing OLE2 (`D0 CF 11 E0`) macro documents renamed to `.docx`/`.xlsx`/`.pptx` and shebang scripts. `open_file_with_default_app` also trusts the IPC-supplied `file_name` over the catalog DB record.
- **Defensive Fix:** Replace the denylist in `open_file_with_default_app` with a strict allowlist of safe document/media extensions, reject extensionless files, derive the filename from the DB record, and verify positive magic-byte headers (e.g., `PK\x03\x04` for OOXML, `%PDF-` for PDF).

---

### `AUDIT-09` — Unscoped Arbitrary Filesystem Read/Write in Custom IPC Commands
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L542-L555`](../src-tauri/src/commands/file_cmds.rs#L542-L555)
  - [`src-tauri/src/commands/file_cmds.rs#L1102-L1185`](../src-tauri/src/commands/file_cmds.rs#L1102-L1185)
  - [`src-tauri/src/commands/file_cmds.rs#L1980-L2066`](../src-tauri/src/commands/file_cmds.rs#L1980-L2066)
  - [`src-tauri/src/commands/backup_cmds.rs#L71-L163`](../src-tauri/src/commands/backup_cmds.rs#L71-L163)
  - [`src-tauri/src/commands/storage_cmds.rs#L628-L647`](../src-tauri/src/commands/storage_cmds.rs#L628-L647)
- **Root Cause & Mechanic:** Although `fs:default` was removed from capabilities, these custom IPC commands accept arbitrary raw path strings from the WebView without verifying they came from a native `rfd` dialog. Additionally, `export_file` joins relative `dest_path` directly onto `downloads` (`file_cmds.rs:1160-1164`) without `safe_join_new`, and `sanitize_virtual_path`/`normalize_virtual_path` miss `CON .txt` (space before dot) and `COM0`/`LPT0` (and `normalize_virtual_path` only checks `RESERVED_NAMES` on the last component).
- **Defensive Fix:** Track dialog-approved paths in backend-only state (single-use tokens populated by `pick_*_dialog` commands) and require file read/write commands to consume them; remove the unused `add_file` IPC command; enforce `safe_join_new` in `export_file` and check trimmed stems (`COM0`–`COM9`, `LPT0`–`LPT9`, `CON`, `PRN`, `AUX`, `NUL`) on all path segments.

---

### `AUDIT-10` — `anchor.rs` Omits `PortmapperConfig::Disabled` (UPnP / NAT-PMP Multicast Leak)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/bin/anchor.rs#L103-L112`](../src-tauri/src/bin/anchor.rs#L103-L112)
- **Root Cause & Mechanic:** Unlike `engine.rs`, `anchor.rs` builds `Endpoint::builder(presets::N0)` without `.portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)`, emitting UPnP SSDP (`239.255.255.250:1900`) and NAT-PMP (`224.0.0.1:5351`) multicast probes on bind/network change.
- **Defensive Fix:** Add `.portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)` to the endpoint builder in `anchor.rs`.

---

### `AUDIT-11` — Direct UDP / IP Leaks in Campus Mode (`reconnect_swarm`, Bare `EndpointId` Dials & `RelayMode::Disabled` Fallback)
- **Severity:** High
- **Affected Files:**
  - [`src-tauri/src/commands/peer_cmds.rs#L538-L563`](../src-tauri/src/commands/peer_cmds.rs#L538-L563)
  - [`src-tauri/src/p2p/engine.rs#L94-L132`](../src-tauri/src/p2p/engine.rs#L94-L132)
  - [`src-tauri/src/storage/hosting_worker.rs#L180-L181`](../src-tauri/src/storage/hosting_worker.rs#L180-L181)
  - [`src-tauri/src/storage/scarcity.rs#L255-L256`](../src-tauri/src/storage/scarcity.rs#L255-L256)
  - [`src-tauri/src/p2p/sync.rs#L865-L871`](../src-tauri/src/p2p/sync.rs#L865-L871)
- **Root Cause & Mechanic:**
  1. `reconnect_swarm` passes the **unsanitized** `addr` (retaining direct IP:port addresses from `bootstrap_peer`) to `bg_ep.connect(addr, iroh_blobs::ALPN)` at line 561.
  2. `AddrFilter::relay_only()` only filters addresses *published* by this node; dialing bare `EndpointId`s in `hosting_worker.rs`, `scarcity.rs`, `file_cmds.rs`, and `sync.rs:866-871` still resolves remote direct IPs via Pkarr/DNS and triggers direct UDP holepunching.
  3. `engine.rs:126-132` permanently falls back to `RelayMode::Disabled` if initial relay bind fails transiently (e.g., captive portal boot on campus).
- **Defensive Fix:** Route `reconnect_swarm` and `broadcast_catalog_event` through `sanitize_endpoint_addr`; do not fall back to `RelayMode::Disabled` when `initial_profile == NetworkProfile::Campus` (let the startup retry loop reconnect to the relay); and avoid direct UDP address resolution/holepunching while in `Campus` mode.

---

## Medium Findings

### `AUDIT-12` — Network Transition & Unknown-SSID Fail-Open Bypasses of Campus Stealth
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/p2p/network_profile.rs#L21`](../src-tauri/src/p2p/network_profile.rs#L21)
  - [`src-tauri/src/p2p/network_profile.rs#L259-L283`](../src-tauri/src/p2p/network_profile.rs#L259-L283)
  - [`src-tauri/src/p2p/network_profile.rs#L622-L647`](../src-tauri/src/p2p/network_profile.rs#L622-L647)
  - [`src-tauri/src/p2p/lan_discovery.rs#L73-L133`](../src-tauri/src/p2p/lan_discovery.rs#L73-L133)
- **Root Cause & Mechanic:** (1) Unrecognized SSIDs default to `NetworkProfile::Trusted` before the user answers the prompt, immediately broadcasting on `255.255.255.255:27888`; (2) `spawn_network_profile_monitor` uses `lock.try_read()` (`network_profile.rs:640`), silently skipping `apply_network_profile_to_endpoint` under write-lock contention; (3) the 60s SSID cache TTL allows `lan_discovery` to keep broadcasting across Home→Campus transitions.
- **Defensive Fix:** Fail closed to `NetworkProfile::Campus` for unknown SSIDs until explicitly trusted; use `blocking_read()` on the monitor thread; invalidate the SSID cache before the 1s debounce and gate `lan_discovery` on an atomic current-profile flag.

---

### `AUDIT-13` — Untrusted Catalog `size_bytes` Bypasses Auto-Hosting Quota, SSD Write Budget & Causes OOM
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/storage/hosting_worker.rs#L139`](../src-tauri/src/storage/hosting_worker.rs#L139)
  - [`src-tauri/src/storage/hosting_worker.rs#L191`](../src-tauri/src/storage/hosting_worker.rs#L191)
  - [`src-tauri/src/storage/scarcity.rs#L188`](../src-tauri/src/storage/scarcity.rs#L188)
  - [`src-tauri/src/storage/scarcity.rs#L258-L268`](../src-tauri/src/storage/scarcity.rs#L258-L268)
- **Root Cause & Mechanic:** When auto-hosting is enabled (private swarm or opted-in public swarm), both workers account quota and the 3 GB daily SSD write budget using the peer-reported `size_bytes` (so advertising `0` bypasses both limits), and `scarcity.rs:258-262` loads the entire downloaded blob into RAM via `get_bytes()`.
- **Defensive Fix:** Measure actual stored bytes from `engine.store.blobs()` after download, evict if actual size exceeds quota/budget, and avoid full-file `get_bytes()` buffering in `scarcity.rs`.

---

### `AUDIT-14` — Unintercepted `<a href>` Navigation & Tailwind CSS Class Injection in `MarkdownEditor.tsx`
- **Severity:** Medium
- **Affected Files:**
  - [`src/components/Viewers/MarkdownEditor.tsx#L68-L83`](../src/components/Viewers/MarkdownEditor.tsx#L68-L83)
  - [`src/components/Viewers/MarkdownEditor.tsx#L131-L136`](../src/components/Viewers/MarkdownEditor.tsx#L131-L136)
  - [`src/App.tsx#L1300-L1303`](../src/App.tsx#L1300-L1303)
  - [`src-tauri/src/lib.rs#L37-L51`](../src-tauri/src/lib.rs#L37-L51)
- **Root Cause & Mechanic:** `DOMPurify` permits `<a href="https://...">` and `class` attributes, and there is no preview `onClick` interceptor or Tauri `on_navigation` policy. Raw HTML in a peer-shared `.md` or `.txt` file can use Tailwind utility classes (`fixed inset-0 z-50 ...`) to overlay the viewport and navigate the main WebView window to an external URL (leaking campus IP and enabling in-app phishing).
- **Defensive Fix:** Remove `'class'` from `ALLOWED_ATTR` (or restrict to `language-*` on `<code>`); intercept `<a>` clicks in `MarkdownEditor.tsx`; add a Tauri `on_navigation` guard in `lib.rs` blocking non-app-origin navigations; render `.txt` files in `<pre>` instead of `marked`.

---

### `AUDIT-15` — ZIP Bomb Ratio Bypass on Spoofed/Sub-10MB Entries & `export_folder_zip` Zip-Slip Sanitizer Bypass
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L1654-L1678`](../src-tauri/src/commands/file_cmds.rs#L1654-L1678)
  - [`src-tauri/src/commands/file_cmds.rs#L1716-L1838`](../src-tauri/src/commands/file_cmds.rs#L1716-L1838)
  - [`src-tauri/src/commands/backup_cmds.rs#L177-L206`](../src-tauri/src/commands/backup_cmds.rs#L177-L206)
  - [`src-tauri/src/commands/backup_cmds.rs#L388`](../src-tauri/src/commands/backup_cmds.rs#L388)
- **Root Cause & Mechanic:** `MAX_ZIP_RATIO` (100:1) is checked only against untrusted central-directory headers and only for entries `> 10 MB`; `.take(MAX_ZIP_ENTRY_SIZE + 1)` ignores remaining global budget; `restore_app_backup` decompresses up to 100 duplicate `p2pstud.db` entries; and `export_folder_zip` uses non-iterative `.replace("..", "")` without normalizing `\`.
- **Defensive Fix:** Enforce `MAX_ZIP_RATIO` against actual decompressed bytes and cumulative ratio, cap `.take()` by remaining global budget, reject duplicate entries in `restore_app_backup`, and sanitize `export_folder_zip` paths via `sanitize_virtual_path`.

---

### `AUDIT-16` — Windows MotW (`Zone.Identifier`) Omitted on `export_folder_zip` & Silent Write Failures
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/commands/file_cmds.rs#L1440-L1448`](../src-tauri/src/commands/file_cmds.rs#L1440-L1448)
  - [`src-tauri/src/commands/file_cmds.rs#L1548-L1551`](../src-tauri/src/commands/file_cmds.rs#L1548-L1551)
  - [`src-tauri/src/commands/backup_cmds.rs#L324-L415`](../src-tauri/src/commands/backup_cmds.rs#L324-L415)
- **Root Cause & Mechanic:** `export_folder_zip` never attaches `Zone.Identifier` (`ZoneId=3`) to the exported ZIP, and `attach_windows_zone_identifier` discards write errors (`let _ = std::fs::write(...)`), allowing unmarked files to be launched by `open_file_with_default_app`.
- **Defensive Fix:** Return `Result<(), String>` from `attach_windows_zone_identifier`, call it on `dest` in `export_folder_zip`, and fail closed (delete temp file and return `Err`) in `open_file_with_default_app` if MotW fails on Windows.

---

### `AUDIT-17` — EXIF / Privacy Metadata Leaks in `add_file`, `upload_file_path` & Multi-Scan / Post-EOI JPEGs
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/storage/metadata_stripper.rs#L10-L22`](../src-tauri/src/storage/metadata_stripper.rs#L10-L22)
  - [`src-tauri/src/storage/metadata_stripper.rs#L63-L67`](../src-tauri/src/storage/metadata_stripper.rs#L63-L67)
  - [`src-tauri/src/commands/file_cmds.rs#L542-L564`](../src-tauri/src/commands/file_cmds.rs#L542-L564)
  - [`src-tauri/src/commands/file_cmds.rs#L2046-L2108`](../src-tauri/src/commands/file_cmds.rs#L2046-L2108)
- **Root Cause & Mechanic:** `add_file` never strips metadata; `upload_file_path` checks `path.extension()` (not magic bytes), skips images >50 MB, falls back to raw bytes on error, and records pre-strip `meta.len()` in SQLite; `strip_jpeg_metadata` copies everything verbatim after the first `0xDA` (SOS), leaking inter-scan `COM`/`APPn` in progressive JPEGs and trailing XMP/Motion Photo data after `EOI` (`0xFF 0xD9`).
- **Defensive Fix:** Dispatch stripping by magic bytes (`\xFF\xD8`, `\x89PNG`) across all upload paths, store `stripped.len()`, scan entropy-coded data to strip inter-scan metadata and truncate at `EOI`, and avoid silent fail-open on malformed images.

---

### `AUDIT-18` — Cross-Network Tombstone/Receipt Replay & `SeedingReceipt` Self-Dealing / Unlimited Replay
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/storage/blob_tracker.rs#L46-L62`](../src-tauri/src/storage/blob_tracker.rs#L46-L62)
  - [`src-tauri/src/storage/blob_tracker.rs#L1688-L1721`](../src-tauri/src/storage/blob_tracker.rs#L1688-L1721)
  - [`src-tauri/src/p2p/sync.rs#L552-L596`](../src-tauri/src/p2p/sync.rs#L552-L596)
  - [`src-tauri/src/storage/db.rs#L167-L178`](../src-tauri/src/storage/db.rs#L167-L178)
- **Root Cause & Mechanic:** `DeletionTombstone` and `SeedingReceipt` signatures lack network/swarm domain separation (allowing cross-network replay). `SeedingReceipt` checks `recipient_node_id == seeder_node_id` using raw string equality instead of `is_matching_node_id` (allowing self-dealing via case/encoding variants), has no `UNIQUE(signature)` constraint in `seeding_receipts` (allowing unlimited replay), and lacks `issued_at` bounds or `bytes_transferred <= blob.size_bytes`.
- **Defensive Fix:** Include the network/swarm identifier in signing payloads, canonicalize both node IDs before self-dealing checks, add `UNIQUE(signature)` on `seeding_receipts`, and validate `issued_at` skew and `bytes_transferred`.

---

### `AUDIT-19` — Rendezvous Unbounded HTTP Read, Eclipse, Ticket/`NodeId` Mismatch & LAN Discovery Blocking
- **Severity:** Medium
- **Affected Files:**
  - [`src-tauri/src/p2p/rendezvous.rs#L55-L92`](../src-tauri/src/p2p/rendezvous.rs#L55-L92)
  - [`src-tauri/src/p2p/rendezvous.rs#L249-L335`](../src-tauri/src/p2p/rendezvous.rs#L249-L335)
  - [`src-tauri/src/p2p/lan_discovery.rs#L124-L169`](../src-tauri/src/p2p/lan_discovery.rs#L124-L169)
- **Root Cause & Mechanic:** `poll_resp.text().await` (`rendezvous.rs:249`) has no body-size limit; `MAX_DIALS_PER_CYCLE = 6` does not deduplicate `peer.node_id` (6 posts eclipse all other peers); `connect_and_sync_discovered_peer` does not verify that the parsed `EndpointTicket`'s `EndpointId` matches the signed `peer.node_id`; `peer.timestamp + 300 >= now` can overflow and has no future upper bound; and `lan_discovery` awaits dials synchronously inside the UDP receive loop with no cooldown.
- **Defensive Fix:** Cap HTTP poll body reads (e.g., 256 KiB), deduplicate `peer.node_id` per cycle, verify `EndpointAddr.id == peer.node_id`, use `saturating_add` plus a future-skew bound, and spawn bounded/cooldown-gated dial tasks in `lan_discovery`.

---

## Low Findings

### `AUDIT-20` — Unused High-Privilege Plugins Registered & Wildcard Window Capability Scope
- **Severity:** Low
- **Affected Files:**
  - [`src-tauri/src/lib.rs#L49-L50`](../src-tauri/src/lib.rs#L49-L50)
  - [`src-tauri/capabilities/default.json#L5-L8`](../src-tauri/capabilities/default.json#L5-L8)
- **Root Cause & Mechanic:** `tauri_plugin_shell::init()` and `tauri_plugin_fs::init()` are still registered despite zero frontend usage, and `"windows": ["main", "*"]` grants default capabilities to any future window.
- **Defensive Fix:** Remove both unused plugins from `lib.rs`/`Cargo.toml`/`package.json` and narrow `"windows"` to `["main"]`.

---

### `AUDIT-21` — Staged `AnchorVoucher::verify` Lacks Trusted-Issuer & Network Binding
- **Severity:** Low *(staged / not yet wired into `sync.rs`)*
- **Affected Files:**
  - [`src-tauri/src/p2p/anchor_voucher.rs#L74-L116`](../src-tauri/src/p2p/anchor_voucher.rs#L74-L116)
- **Root Cause & Mechanic:** `verify()` trusts the self-supplied `anchor_node_id` without checking a trusted-anchor allowlist, rejecting `anchor_node_id == subject_node_id`, binding a network ID, or bounding `issued_at`/`expires_at`.
- **Defensive Fix:** Require a trusted-anchor public key allowlist, network domain separation, non-self issuance, and TTL bounds before wiring vouchers into governance.

---

## Verified Clean Areas
- **Prototype Pollution (`App.tsx`, `FileTree.tsx`, `FileRow.tsx`):** Virtual folder indexing uses `Map`/`Set` rather than plain objects.
- **PDF.js Sandbox ([`src/components/Viewers/PdfViewer.tsx`](../src/components/Viewers/PdfViewer.tsx)):** `isEvalSupported: false`, `enableXfa: false`, bundled local worker, canvas-only rendering (no annotation/text layers).
- **`auto_host_public_files` Guard & Diagnostic Probes:** `is_auto_hosting_allowed` is enforced in both `hosting_worker.rs` and `scarcity.rs` (default `false`); `diagnostic_cmds.rs` only probes `euc1-1.relay.n0.iroh.link:443`; all three `engine.rs` builders set `PortmapperConfig::Disabled`.
