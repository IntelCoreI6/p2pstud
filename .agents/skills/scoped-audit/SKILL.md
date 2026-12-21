---
name: scoped-audit
description: Run a token-efficient 3-thread scoped security and architecture audit using AUDIT_PROMPT.md. Use when the user asks for a security audit, red-team review, or multi-track hardening pass on p2pstud.
---

# Scoped Audit

Execute a structured 3-thread audit referencing `AUDIT_PROMPT.md` while strictly excluding `Cargo.lock`, `package-lock.json`, `target/`, `node_modules/`, and `docs/archive/`.

## Thread 1 — Backend, P2P & Storage (`src-tauri/src/`)
- **Tracks:** 1 (Campus Stealth / IDS), 2 (Crypto & Identity), 4 (SQLite / Redb / Eviction), 5 (Path Traversal & Zip-Slip), 6 (Consensus & Anti-Abuse), 8 (Async Concurrency & DoS).
- **Files:** `src-tauri/src/p2p/*.rs`, `src-tauri/src/storage/*.rs`, `src-tauri/src/bin/anchor.rs`.
- **Output:** Findings in `AUDIT_PROMPT.md` deliverable schema (`[VULN-ID]`, severity, root cause, PoC, diff).

## Thread 2 — Frontend, Tauri IPC & Supply Chain (`src/` + `src-tauri/src/commands/`)
- **Tracks:** 3 (Tauri v2 Capabilities, IPC, Webview/XSS/PDF), 7 (Auto-Updater & Detached Execution).
- **Files:** `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/lib.rs`, `src-tauri/src/commands/*.rs`, `src/App.tsx`, `src/components/Viewers/*.tsx`.
- **Output:** Findings in `AUDIT_PROMPT.md` deliverable schema.

## Thread 3 — Final `git diff` Red-Team & Gate Verification
- Review `git diff` of all proposed fixes from Threads 1–2 for regressions, bypasses, or broken Campus Stealth / Public Safety invariants.
- Run the `verify-and-bump` skill gates (`cargo clippy`, `cargo test`, `npm run test -- --run`, `npm run build`).
