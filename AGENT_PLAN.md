# P2P Campus Workspace — Agent Build Plan

> **For the executing agent:** Read this file at session start to orient on current state and active tasks. Update the `## Live Status` header and `## Active / Next Tasks` after completing work.
>
> **Companion files:**
> - `AGENTS.md` — Orchestrator checklist, subagent file ownership, handoff format
> - `.agents/rules/` — Always-on invariants and scoped Rust/Frontend rules
> - `.agents/skills/` — On-demand skills (`/verify-and-bump`, `/scoped-audit`)
> - `REQUIREMENTS.md` — Living requirements specification (`R1–R25`)
> - `CHANGELOG.md` — Chronological history & completed milestones

---

## Live Status

- **Current Version:** `v0.2.0`
- **Last Completed Milestone:** `v0.2.0` Release (major breaking protocol bump superseding `v0.1.66`) — Tracks 1–8 security hardening + merged upstream PRs `#88`–`#116` (including `#106` peer relay validation, `#109` canonical `deleted_blobs` & SQL cross-owner tombstone guards, `#110` lowercase blob hashes, `#114` tiered LRU `AnchorRateLimiter`, React 19, Tailwind CSS v4, Vite 6, Vitest 4, Node `>=22`) + `Cargo.lock` version sync + unified AGY `.agents/` docs structure; see [CHANGELOG.md](./CHANGELOG.md).
- **Build & Test Baseline:** `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --offline -- -D warnings` (**0 warnings**), `cargo test --manifest-path src-tauri/Cargo.toml --offline` (**262 passed, 0 failed**: 238 lib, 14 anchor, 5 async_nonblocking, 5 sync_batch_benchmark), `npm run test -- --run` (**36 files, 224 passed, 0 failed**), `npm run build` (**passed**).
- **Next Action:** Clear online supply-chain items (`T7-04` + GitHub Dependabot alert `#20`), then prioritize Signed Peer Exchange (`R2.12`) and Anchor-based rendezvous (`R2.13`) to reduce reliance on public `ntfy` servers.

---

## Active / Next Tasks

| Priority | Req ID | Task | Status | Notes |
|---|---|---|---|---|
| **High** | R25.1 | Resolve GitHub Dependabot alert `#20` & `T7-04` supply-chain upgrades | 📋 Planned | Upgrade `rusqlite` (`0.31.0` → `>= 0.34`, bundled SQLite past `3.45.1` for CVE-2025-29087 / CVE-2025-3277 / CVE-2025-6965), pin `docker/Dockerfile` base images to verified `@sha256:...` digests, and run `cargo audit` online. |
| **High** | R2.12 | Signed Peer Exchange (PEX) in `SyncMessage` (`sync.rs`) | 📋 Planned | Exchange bounded, signed active-peer tickets during QUIC catalog sync so discovering any single peer reveals the rest of the swarm without relying on `ntfy`. |
| **High** | R2.13 | Anchor-based rendezvous over QUIC/443 or HTTPS (`anchor.rs`) | 📋 Planned | Add an authenticated peer-introducer endpoint to the anchor daemon to drop public `ntfy` dependency, 4096-byte payload limits, and public spam/flooding. |
| **Medium** | R2.14 | Invite links / QR codes for private study groups | 📋 Planned | Bundle passphrase + 1–2 online peer/anchor tickets for zero-config onboarding (paired with PEX). |
| **Medium** | R2.16 | Wire or remove dead `is_discovery_allowed` stub (`network_profile.rs`) | 📋 Planned | Currently only called by its own unit test; does not actually control `presets::N0` lookup or `lan_discovery`. Align policy enforcement with actual discovery behavior. |
| **Medium** | R2.17 | Migrate `derive_sync_alpn` (`sync.rs`) to Argon2id master key | 📋 Planned | Currently uses single-round BLAKE3 (`p2pstud-net-secret:{trimmed}`); reuse cached Argon2id master key from `rendezvous.rs` in the next planned protocol bump. |
| **Medium** | R25.2 | Default-off / experimental warning for open-swarm mode | 📋 Planned | Steer users toward invite-only private swarms until Phase 3 institutional identity exists to resist open-swarm Sybil/abuse risks. |
| **Medium** | R25.3 | Real-world soak testing, RAM check & parser fuzzing | 📋 Planned | Test on real `eduroam`/campus Wi-Fi, verify end-to-end Windows/Linux auto-update, measure ≤ 120 MB idle RAM under load, and add `cargo-fuzz` targets (sync, ZIP, EXIF, announcement). |
| **Low** | R2.15 | Optional Mainline DHT (BEP 44 / `pkarr`) discovery | 📋 Planned | **Trusted networks only** (strictly disabled on Campus stealth) for zero-server fallback when `ntfy` and anchors are unavailable. |
| — | R14.4 | Phase 3 Institutional Auth (`docs/KULEUVEN_AUTH_SPEC.md`) | ⏳ Deferred | Do not implement until zero-domain / light-VPS constraints are lifted. |
| — | R5.5–R5.7 | Anchor userspace rate limiter activation (`SessionLimiter`) | ⏳ Staged | Use Linux `tc` / `wondershaper` on VPS until `iroh-blobs` exposes per-stream hooks. |

---

## Repo Layout (High-Level)

| Path | Purpose |
|---|---|
| `.agents/rules/` | Always-on invariants & glob-scoped Rust/Frontend rules |
| `.agents/skills/` | On-demand runbooks & slash commands (`/verify-and-bump`, `/scoped-audit`) |
| `src-tauri/src/p2p/` | Iroh engine, identity, relay, rendezvous, LAN discovery, network profile, sync, bandwidth |
| `src-tauri/src/storage/` | SQLite DB, blob tracker, eviction, scarcity, hosting worker, metadata stripper, path utils, pruning |
| `src-tauri/src/commands/` | Tauri IPC commands (files, peers, storage, backups/updater, diagnostics) |
| `src-tauri/src/bin/anchor.rs` | Headless anchor daemon (+ `docker/` deployment configs) |
| `src/` | React 19 + TypeScript + Vite 6 + Tailwind v4 UI (`Explorer/`, `Viewers/`, `Modals/`, `Onboarding/`, `Settings/`, `Footer/`, `ui/`) |
| `docs/` | Deferred Phase 3 spec & dated security audit reports (`docs/archive/` excluded from default context) |
| `.github/workflows/build.yml` | SHA-pinned multi-platform CI & release workflow |
