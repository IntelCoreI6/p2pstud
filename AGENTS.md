# AGENTS.md — Orchestrator & Subagent Entrypoint

> Slim entrypoint for multi-agent work in `p2pstud`. Always-on invariants and domain rules live in `.agent/rules/`; repeatable procedures live in `.agent/workflows/`.

## Companion Docs & Rules
- `.agent/rules/00-core-invariants.md` — Always-on context exclusions, versioning, Campus Stealth, and Public Safety invariants.
- `.agent/rules/rust-backend.md` — Scoped rules for `src-tauri/**`.
- `.agent/rules/frontend-react.md` — Scoped rules for `src/**`.
- `.agent/workflows/verify-and-bump.md` — Full build/test verification and 3-manifest patch version bump.
- `.agent/workflows/scoped-audit.md` — 3-thread security audit workflow referencing `AUDIT_PROMPT.md`.
- `AGENT_PLAN.md` — Current project status, file map, and active/next tasks.
- `REQUIREMENTS.md` — Living requirements specification (R1–R24) and changelog.

---

## Orchestrator Startup Checklist
1. Read `AGENT_PLAN.md` (live status & active tasks) and `REQUIREMENTS.md` (if requirements changed).
2. Run `cargo check --workspace` if modifying Rust code to establish baseline compiler state.
3. Spawn parallel subagents only for independent file-ownership scopes (see table below).
4. After subagents finish, run verification gates:
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `npm run test -- --run && npm run build`
5. If changes fix a bug/regression, bump the patch version (`x.x.Z`) in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
6. Update `AGENT_PLAN.md` live status and commit.

---

## Agent Roster & File Ownership

| Agent | Owns (Write) | Must NOT Touch |
|---|---|---|
| **OrchestratorAgent** | `AGENT_PLAN.md`, `REQUIREMENTS.md`, `AGENTS.md`, `.agent/`, root `Cargo.toml`, `git commit` | — |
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
