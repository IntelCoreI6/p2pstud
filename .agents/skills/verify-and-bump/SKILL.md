---
name: verify-and-bump
description: Run all Rust and frontend verification gates, bump the 3-manifest patch version and lockfiles in lockstep, and update AGENT_PLAN.md and CHANGELOG.md. Use after completing any bug fix, security hardening, or feature change in p2pstud.
---

# Verify and Bump

Run this procedure after completing any bug fix, security hardening, or feature change.

1. **Run Rust verification gates:**
   ```bash
   cargo check --locked --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
2. **Run Frontend verification gates:**
   ```bash
   npm run test -- --run
   npm run build
   ```
3. **Bump patch version (`x.x.Z`) in lockstep** (skip only for docs/agent-config-only changes):
   - `package.json` (`"version"`)
   - `src-tauri/Cargo.toml` (`version =`)
   - `src-tauri/tauri.conf.json` (`"version"`)
   - Refresh lockfiles to match the bumped version without upgrading third-party dependencies, then re-verify locked Cargo metadata:
     ```bash
     cargo update --workspace --offline
     npm install --package-lock-only
     cargo check --locked --workspace
     ```
4. **Update project docs:**
   - `AGENT_PLAN.md`: update `Current Version`, `Last Completed Milestone`, `Build & Test Baseline`, and `Next Action` in `## Live Status`, and update `## Active / Next Tasks`.
   - `CHANGELOG.md`: add a concise dated entry summarizing the change.
   - `REQUIREMENTS.md`: update only if a requirement status or dependency changed.
5. **Check `git status` and `git diff --stat`** to confirm no unintended files, lockfile noise, or version mismatches exist.
