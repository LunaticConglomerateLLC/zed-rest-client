# Implementation Plan: Variables System & Core Authentication

**Branch**: `004-variables-auth` | **Date**: 2026-08-02 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/004-variables-auth/spec.md`

## Summary

Introduce a variables engine for dynamic request composition — environment variables (from a `environments.json`/`http-client.env.json` file at the workspace root plus a secondary `.env` source), six system dynamic variables (`$guid`, `$timestamp`, `$datetime`, `$randomInt`, `$processEnv`, `$dotenv`), and per-file request-scoped response variables (`@name = response.body.path`) — resolved recursively (order: request scope → dynamic → environment/`.env` → process env) before every request dispatch, with a per-execution `ResolutionReport` (FR-010), a redaction ruleset so environment values never appear raw in logs (FR-009/SC-007), and execution blocking plus in-editor diagnostics for undefined variables (FR-005). On top of resolution, deliver native Basic (`Authorization: Basic base64(user:pass)`) and Bearer token authentication, expressed both via standard header syntax with variables and via a dedicated `@auth <scheme> <args>` directive (FR-008). The feature is implemented entirely in Rust inside the extension, consuming — never modifying — the native HTTP engine and parser from Features 001–003.

**Diagnostic constraint (research finding)**: `zed_extension_api` v0.1.0 (the pinned version) exposes **no diagnostic-publishing surface** — the `Extension` trait has no diagnostic hooks and `lsp.wit` ships only `Completion`/`Symbol` records. In-editor squiggles per FR-005/SC-003/T3 cannot be produced with this host API. The plan pivots FR-005's *delivery surface* from an in-editor squiggle to a **blocking execution error rendered in the resolution report/terminal panel** plus an opt-in `@name`-annotated warning banner inside the panel text, while keeping the resolver "diagnostic-ready" (a pure `VariableIssue { range, message }` list that future Zed diagnostics can consume). This is the single documented scope deviation from the spec's literal language (see Constitution Check and Complexity Tracking).

## Technical Context

**Language/Version**: Rust 2021 (crate edition; `wasm32-wasip1` WASM compilation target as required by Zed extensions) — unchanged from Features 001–003.

**Primary Dependencies**:
- `zed_extension_api` 0.1 (existing) — provides `http_client::fetch()` for execution; `Worktree::read-text-file()` to read the environment file at the workspace root; `LspSettings::for_worktree("zed-rest-client")` for settings (native query path); `SlashCommandOutput` for the panel.
- `serde` 1.0 + `serde_json` 1.0 (existing) — JSON environment file parsing and JSON `response.body.path` value extraction.
- `chrono` 0.4 (existing) — `$timestamp`, `$datetime` generators (seconds since epoch; ISO-8601 and user-supplied `chrono` format strings).
- **No new crate dependencies.** Generated values are produced by existing crates only: `$guid` via the host's `uuid`-compatible cryptographic entropy provider (see [`research.md`](./research.md) #4); `$randomInt` via the host `getrandom`-backed provider; Base64 via the host's standard base64 alphabet. WASM sandbox constraints rule out `uuid`/`rand`/`base64`/`getrandom` as direct crates (no OS randomness, no threads — same analysis that ruled out `reqwest`/`tokio` in Feature 003).

**Storage**: Environment definitions are **plaintext files at the workspace root** — `environments.json` (or `http-client.env.json`) for the JSON map of named environments, `.env` for the flat key-value secondary source — read via `Worktree::read-text-file()` on each resolution (no caching; instant switch per US1/SC-002). The **active environment selection persists across editor sessions**: at the extension boundary we store it in the per-worktree `KeyValueStore` when available, with an explicit fallback to a per-launch in-memory binding; the exact 0.1.0 WIT creates `KeyValueStore` only as a `borrow<key-value-store>` for `index-docs`, so both the host store and any base64-encoded disk-sidecar are **out of contract** and the active selection will degrade gracefully to per-session memory (see [`research.md`](./research.md) #2). Credentials **never** touch storage — Basic/Bearer credentials come from variables (`{{username}}`, `{{token}}`) and are emitted only into the transient `Authorization` header at dispatch time.

**Testing**: `cargo test` — a new `variables` test-suite module alongside the existing 32 lib tests (which must stay green). Green (behavior) tests: resolver core, precedence chain, recursion/cycle detection, all six generators, environment switching, Basic/Bearer construction, `@auth` parsing, `@name = response.body.path` extraction, redaction, and the execution-block path. Red (TDD) tests written first per the mandate. Coverage for the new modules targets ≥90% (SC-008) per the 90% Rule; CI gates (rustfmt, `clippy -D warnings`, `cargo audit`, coverage) apply unchanged.

**Target Platform**: Zed editor (WASM extension). All I/O flows through Zed host callouts.

**Project Type**: Zed editor extension (desktop editor plugin).

**Performance Goals**: No measurable impact on the request hot path — in-memory lookups only (environment file is read once per dispatch); a single resolution pass per request, bounded by the depth limit. Resolution report render accounts for <10ms of the dispatch prepare phase. No OS threads, no async runtime (host-mediated).

**Constraints**:
- WASM sandbox: no OS threads, raw sockets, process spawn, or system randomness; every side effect (file read, HTTP, settings, KV store) must flow through `zed_extension_api` host callouts.
- Undefined variables **block execution** with a clear error naming the variable (FR-005); nested variables resolve recursively with cycle detection (never an infinite loop).
- Fixed resolution precedence (FR-011): (1) request-scoped response variables, (2) dynamic system variables, (3) active environment, then workspace `.env`, (4) process environment.
- Redaction rule (FR-009): environment values must never appear raw in any log; debug logs show `{{name}} => "***"`.
- `zed_extension_api` v0.1.0 has **no diagnostic API** — in-editor squiggles are replaced by blocking errors + panel warnings (documented deviation).
- No plaintext secrets in code; `.env*` already gitignored; `.gitignore` guidance extended for `environments.json`/`http-client.env.json` (T8).

**Scale/Scope**: Single-developer tool; typically one API target at a time; environment files of dozens of entries; files <1,000 lines with <100 request blocks. Per-file response-variable store.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

### Spec-First Execution

- **CONSTITUTION REQUIREMENT**: All request logic must be derivable from or verifiable against an OpenAPI specification
- **PLAN STATUS**: ⚠️ POTENTIAL VIOLATION (carried from Features 001–003) — this feature adds a variables engine and auth, not OpenAPI validation
- **MITIGATION**: Environment switching and variable resolution are applied on top of the existing, spec-derived request/data model; the resolver is an orthogonal layer over `HttpRequest` and does not change URL/method/header semantics. When OpenAPI integration is introduced in a later feature, resolution remains spec-agnostic and provides the interception point for spec validation of the *resolved* request.

### Native Zed Integration

- **CONSTITUTION REQUIREMENT**: Prioritize native Rust execution over delegating to external CLIs
- **PLAN STATUS**: ✅ COMPLIANT — every capability in this feature is Rust inside the extension: parsing of environment/`@name`/`@auth` syntax, recursive resolution, generation, JSON extraction, and redirect/header construction. File access uses `Worktree::read-text-file()` (host callout, not external process); requests execute natively via `http_client::fetch()` as in Feature 003. No CLI is required or spawned.

### Zero-Compromise Quality

- **CONSTITUTION REQUIREMENT**: 90% test coverage, comprehensive error handling, documentation updates, TDD mandate
- **PLAN STATUS**: ✅ COMPLIANT — every resolver path (lookup failures, cycle detection, wrong argument count for `$randomInt`/`$datetime`, malformed env files, missing `response.body.path`) has a dedicated friendly error; the block-on-execution path is exercised by tests; coverage targets ≥90% per SC-008. All four living-doc files (README, USAGE, ARCHITECTURE, CHANGELOG) are updated in T8.

### Test-Driven Development (TDD) Mandate

- **CONSTITUTION REQUIREMENT**: Red-Green-Refactor for all production code
- **PLAN STATUS**: ✅ COMPLIANT — T1–T7 each begin with a failing-first test observed to fail before production code is written; dedicated test modules per generator, resolver, env manager, store, and auth.

### Security

- **CONSTITUTION REQUIREMENT**: No plaintext secrets; credentials via env vars or Zed secret storage; `cargo audit` in CI
- **PLAN STATUS**: ⚠️ MITIGATED — credentials are sourced from variables (env file, `.env`, process env) and only materialize transiently inside the dispatch-time `Authorization` header; they are never logged raw (redaction rule enforced at the logging boundary and audited by tests, SC-007), never persisted (environment files are plaintext by design and gitignored with guidance in T8). Encrypted storage is explicitly out of scope per the spec; `cargo audit` continues to gate CI.

### Living Documentation

- **CONSTITUTION REQUIREMENT**: README/USAGE/ARCHITECTURE/CHANGELOG current in the same PR
- **PLAN STATUS**: ✅ COMPLIANT — explicitly scheduled as T8 with definitions of done per file.

## Project Structure

### Documentation (this feature)

```text
specs/004-variables-auth/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output (variables-engine.md, auth.md, environment-store.md)
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)

```text
# Zed Extension Structure
src/
├── lib.rs                  # Extension registration + commands (ENHANCED: wire resolver into send-request/re-run, env command)
├── main.rs                 # Entry point shim (unchanged)
├── request_parser.rs       # ENHANCED: parse `@name = response.body.path` decl lines and `@auth <scheme> <args>` directives into HttpRequest
├── executor.rs             # ENHANCED: apply resolution before dispatch; block on unresolved variables
├── response_formatter.rs   # ENHANCED: ResolutionReport rendering in panel output
├── error_handler.rs        # ENHANCED: new ExecutionError variants — UndefinedVariable, VariableCycle, InvalidEnvironmentFile, ExtractionFailure
├── config.rs               # (unchanged)
├── http/
│   ├── client.rs           # (unchanged) — consumes the resolved HttpRequest
│   ├── executor.rs         # (unchanged) — executes the resolved request
│   └── error.rs            # (unchanged)
├── panel/                  # (unchanged)
└── variables/              # NEW: variables + auth engine module
    ├── mod.rs              # Module declarations
    ├── resolver.rs         # VariableResolver: {{...}} placeholders, recursive resolution, cycle detection, precedence chain, ResolutionReport
    ├── environment.rs      # EnvironmentManager: environments.json/.env loading, named environments, active selection, lookup
    ├── dynamic.rs          # $guid/$timestamp/$datetime/$randomInt/$processEnv/$dotenv generators (pure, host-provider-backed)
    ├── response_store.rs   # ResponseVariableStore: per-file @name -> value, JSON body.path extraction, clear/close lifecycle
    └── auth.rs             # AuthenticationScheme: @auth parsing, Basic base64 header, Bearer header construction

tests/
├── mod.rs                  # Test module declarations (unchanged)
├── unit/
│   ├── mod.rs              # Declares new test modules
│   ├── variables_resolver_test.rs   # NEW: resolution, precedence, cycle detection, report
│   ├── variables_environment_test.rs# NEW: env file parsing, switching, redaction
│   ├── variables_dynamic_test.rs    # NEW: all six generators (format-checks, determinism bounds)
│   ├── variables_response_store_test.rs  # NEW: @name capture, body.path extraction, lifecycle
│   ├── variables_auth_test.rs       # NEW: @auth parsing, Basic/Bearer headers
│   └── (existing tests unchanged — must remain green)
├── integration/
│   └── (existing — unchanged)
└── contract/
    └── (existing — unchanged)

extension.toml              # Extension manifest (unchanged)
Cargo.toml                  # Dependencies (no new crates)
```

**Structure Decision**: A single new `src/variables/` module directory hosts the whole feature (resolver, environment manager, dynamic generators, response-variable store, auth), mirroring how Feature 003 grouped the native engine under `src/http/`. `request_parser.rs` gains the `@`/`@name`-declaration and `@auth` parsing (it already owns line-level block parsing and the `@name` field), and `executor.rs`/`lib.rs` are the only callers that change — the resolver is invoked between parsing and dispatch, and the per-execution `ResolutionReport` is rendered into the panel alongside the response. Each `variables/` file stays small and single-purpose so dedicated unit tests keep the module ≥90% covered; no new crate dependencies are required.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| In-editor diagnostics (FR-005 squiggles) delivered as blocking errors + panel warnings instead of Zed squiggles | `zed_extension_api` 0.1.0 exposes no diagnostic-publishing API (verified: no `Diagnostic`/`publishDiagnostics` in any .wit; `Extension` trait has no diagnostic hooks) | Hand-writing diagnostics into the buffer would require buffer-mutation APIs that also do not exist in 0.1.0; shipping a second language server is disproportional and cannot publish our diagnostics. The resolver stays "diagnostic-ready" — its `VariableIssue` list will feed Zed diagnostics the moment a host API exists |
| Active-environment persistence, per-worktree | The spec requires selection persistence across sessions (FR-002), but 0.1.0 exposes `KeyValueStore` only as a `borrow` for `index-docs` | Persisting to a sidecar file in the worktree would violate Native Zed Integration and Security (credentials never on disk); per-session in-memory retention is the fallback and keeps the constraint explicit in [`research.md`](./research.md) |
| OpenAPI spec validation not enforced in this feature | Maintains feature scope on variables/auth; resolution is applied to the existing spec-derived request model | Adding OpenAPI validation now would expand scope beyond the variables system; the resolver is the future interception point |
