---
trigger: glob
globs: src-tauri/**
---

# Rust Backend Rules (`src-tauri/**`)

## Async & Lock Hygiene
- All Tauri IPC commands must be `async fn`; never call `block_on` inside a command.
- Never hold `std::sync::Mutex` (including `db.lock()`) across `.await` points; use `tokio::sync::{Mutex, RwLock}` for async state.
- Offload heavy synchronous I/O, ZIP extraction, image metadata stripping, Argon2id key derivation, and large SQLite operations to `tokio::task::spawn_blocking`.
- Store `IrohEngine` in `Arc<RwLock<Option<IrohEngine>>>` and return clean errors if uninitialized; sanitize all IPC errors with `sanitize_ipc_error` (`src-tauri/src/commands/mod.rs`) and redact paths in logs with `redact_sensitive_path`.
- Register every new `#[tauri::command]` in `src-tauri/src/lib.rs` via `tauri::generate_handler![...]`.

## Security & Identity
- Sanitize all filesystem paths through `safe_join` / `safe_join_new` (plus `validate_relative_fs_input` / `is_symlink_or_reparse_point`) and virtual paths through `sanitize_virtual_path` (`src-tauri/src/storage/path_utils.rs`).
- Always compare peer/owner Node IDs using `is_matching_node_id` (handles base32 vs hex canonicalization).
- Preserve `0o600` / restricted Windows ACLs on `iroh_secret.key` (atomic `tempfile` + `sync_all` + `persist_noclobber`) and never log `network_secret` passphrases.
- Enforce `v3` channel-separated length-prefixed Ed25519 signatures (`ALLOW_LEGACY_OPEN_SIGNATURES = false`), port-443 HTTPS validation, and `is_restricted_ip()` / `SafeDnsResolver` on all custom remote URLs.

## Verification Gates
Before finishing any Rust backend change, both gates must pass cleanly:
```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
