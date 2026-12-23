# AGENTS.md — Orchestrator & Subagent Entrypoint

> Slim entrypoint for multi-agent work in `p2pstud`. Always-on invariants and domain rules live in `.agents/rules/`; repeatable procedures live in `.agents/skills/`.

## Companion Docs, Rules & Skills
- `.agents/rules/00-core-invariants.md` — Always-on context exclusions, versioning, Campus Stealth, and Public Safety invariants.
- `.agents/rules/rust-backend.md` — Scoped rules for `src-tauri/**`.
- `.agents/rules/frontend-react.md` — Scoped rules for `src/**`.
- `.agents/skills/verify-and-bump/SKILL.md` — Full build/test verification, lockstep 3-manifest + lockfile patch version bump, and doc updates (`/verify-and-bump`).
- `.agents/skills/scoped-audit/SKILL.md` — 3-thread security audit skill referencing `AUDIT_PROMPT.md` (`/scoped-audit`).
- `AGENT_PLAN.md` — Live status, test baseline, and prioritized next tasks.
- `REQUIREMENTS.md` — Living requirements specification (`R1–R25`).
- `CHANGELOG.md` — Chronological history and completed milestones.
- `docs/` — Phase 3 specs (`KULEUVEN_AUTH_SPEC.md`) and dated security audit reports (`SECURITY_AUDIT_REPORT_v0.1.58.md`, `SECURITY_AUDIT_REPORT_v0.1.61.md`).

---

## Orchestrator Startup Checklist
1. Read `AGENT_PLAN.md` (live status & active tasks) and `REQUIREMENTS.md` (if requirements changed).
2. Run `cargo check --workspace` if modifying Rust code to establish baseline compiler state.
3. Spawn parallel subagents only for independent file-ownership scopes (see table below).
4. After subagents finish, run verification gates:
   - `cargo check --locked --workspace`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `npm run test -- --run && npm run build`
5. If changes fix a bug/regression, bump the patch version (`x.x.Z`) in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`, and refresh `Cargo.lock` (`cargo update --workspace --offline`) and `package-lock.json` (`npm install --package-lock-only`).
6. Update `AGENT_PLAN.md` live status, add a `CHANGELOG.md` entry, and commit.

---

## Agent Roster & File Ownership

| Agent | Owns (Write) | Must NOT Touch |
|---|---|---|
| **OrchestratorAgent** | `AGENT_PLAN.md`, `REQUIREMENTS.md`, `CHANGELOG.md`, `AGENTS.md`, `.agents/`, root `Cargo.toml`, `git commit` | — |
| **RustBackendAgent** | `src-tauri/src/p2p/`, `src-tauri/src/storage/`, `src-tauri/src/commands/`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/capabilities/` | `src/`, `src-tauri/src/bin/anchor.rs`, `docker/` |
| **FrontendAgent** | `src/`, `index.html`, `vite.config.ts`, `package.json`, `tailwind.config.js` | `src-tauri/`, `docker/`, `Cargo.toml` |
| **AnchorDaemonAgent** | `src-tauri/src/bin/anchor.rs`, `docker/` | `src-tauri/src/` (non-bin), `src/` |
| **TestingAgent** | `src-tauri/tests/`, `#[cfg(test)]` blocks, `src/__tests__/`, `.github/workflows/build.yml` | Production logic outside tests |
| **DocsAgent** | `README.md`, `docs/`, `AUDIT_PROMPT.md` | Any `.rs` or `.ts`/`.tsx` source files |

---

## Inter-Agent Handoff Format

When a subagent completes its scope, report back to the Orchestrator with:

```text
AGENT: <AgentName>
SCOPE COMPLETED: <brief summary>
FILES WRITTEN: <list of file paths>
GATES PASSING: <yes/no + test counts>
BLOCKERS: <none | description>
NEXT SUGGESTED ACTION: <what orchestrator should do next>
```
