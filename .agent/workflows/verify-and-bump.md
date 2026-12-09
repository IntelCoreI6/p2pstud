---
description: Run all Rust and frontend verification gates, bump patch version in sync, and update AGENT_PLAN.md
---

# Verify and Bump Workflow

Use this workflow after completing any bug fix, security hardening, or feature change.

1. **Run Rust verification gates:**
   ```bash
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
4. **Update `AGENT_PLAN.md`:**
   - Update `Last session`, `Last completed task`, and `Next action` in the live status header.
   - Record the completed milestone or task summary.
5. **Check `git status` and `git diff --stat`** to confirm no unintended files, lockfile noise, or version mismatches exist.
