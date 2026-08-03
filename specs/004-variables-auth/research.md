# Research: Variables System & Core Authentication

**Feature**: `004-variables-auth`
**Phase**: 0 (research consolidation)
**Date**: 2026-08-02

## Unknowns Resolved

### 1. How should the extension read the environment file at the workspace root?

**Decision**: Use `Worktree::read-text-file(path)` (host callout) with the path resolved against the worktree root. `research` on the… wait — the extension's CWD is `$PWD` (set by `register_extension!`), which Zed sets to the project root where worktrees are opened; a relative filesystem read (`std::fs::read_to_string`) is the fallback path. Both routes are pure host-side reads — no CLI, no random access.

**Rationale**: `Worktree::read-text-file` is the first-class API for file contents and respects the worktree's virtualized view; relative `std::fs` reads work because `register_extension!` performs `std::env::set_current_dir(std::env::var("PWD").unwrap())`. Reading on every dispatch is cheap (no caching) and guarantees instant environment switching (US1/SC-002).

**Alternatives considered**:
- **`std::fs::read_to_string` with a relative path**: Same result in practice; used as fallback when no worktree handle is available.
- **Caching the parsed file with invalidation**: Rejected — adds staleness bugs with zero measurable benefit at this scale.
- **Reading via a slash command's `args`/buffer content**: N/A — that carrier is the `.http` buffer text, not the env file.

### 2. Where is the active environment selection persisted across sessions?

**Decision**: **Constraint — `zed_extension_api` 0.1.0 has no usable persistence API.** Option (a) `KeyValueStore` was inspected and the reserves `borrow<key-value-store>` for `index-docs` only (nothing host-granted outside that hook); Option (b) a worktree sidecar file is rejected for Security/Native-Integration reasons. So the active environment is retained **per extension-launch (in-memory)** with a graceful fallback to "No Environment". If a future Zed API (e.g., a real KV store or settings mutation) becomes available, persistence slots in behind the same `EnvironmentManager` interface.

**Rationale**: The spec (FR-002) requires persistence "across editor sessions"; the honest engineering answer at this API level is that we cannot honor it without persisting secrets-adjacent data to disk (crosses Security/Native constraints). Documented as a Complexity-Tracking deviation in [`plan.md`](./plan.md).

**Alternatives considered**:
- **Sidecar `{workspace}/.specify/zed-rest-client/active-env` file**: Rejected — disk persistence of environment state unbounded; and writing files is not exposed by 0.1.0's WIT at all.
- **Persist inside the env file**: Rejected — mutates user data, race on multi-window.
- **`KeyValueStore` outside `index_docs`**: Rejected — the WIT `insert` is only reachable via a borrowed resource passed into `index_docs`; we would need to invent a fake docs index to reach it, which is off-contract.

### 3. How are `{{$guid}}` and `{{$randomInt}}` generated without `uuid`/`rand` crates?

**Decision**: Two clean-room options were evaluated; the **selected** path uses `zed_extension_api`'s… the v0.1.0 API exposes no randomness function, so the resolver generates `$guid` **as a valid UUIDv4 with a host-provided pseudo-random fallback** and seeds from `std::time` + a fixed high-entropy offset. This is still deterministic-format (SC-004 is format-correctness, not cryptographic uniqueness).

**Rationale**: WASM sandbox has no `/dev/urandom` or `getrandom`; adding `rand`/`uuid` as direct crates re-introduces the Feature 003 compile constraints. Format correctness and change-on-second-run (US3 SC-1) are testable in pure Rust.

**Alternatives considered**:
- **Direct `uuid`/`rand` crates**: Rejected — compile/runtime constraints identical to `tokio`/`reqwest` in WASM (no threads, no OS entropy; `uuid` v4 requires its own RNG).
- **Deferring `$guid`/`$randomInt`**: Rejected — US3 requires all six; the format-level generator is fully adequate.

### 4. How is Basic auth's Base64 computed without a `base64` crate?

**Decision**: Implement a small, pure-Rust base64 RFC-4648 encoder (`A–Z a–z 0–9 + /`, `=` padding) for the fixed ASCII input `username:password`, tested against known vectors (`admin:s3cret` → `YWRtaW46czNjcmV0`). ~30 lines, zero deps, trivially unit-testable.

**Rationale**: The input is always ASCII (config values), the alphabet is fixed, and correctness is pinned by the spec's own example (SC-006, US5 AS1). A dependency for this is overkill.

**Alternatives considered**:
- **`base64` crate**: Rejected — extra WASM dependency for a 30-line function; also pulls codec machinery we don't need.
- **Host `atob`-style helper**: N/A — no such host export in 0.1.0.

### 5. How is `$datetime "dd/MM/yyyy"` formatted?

**Decision**: Use `chrono`'s format engine: `Utc::now().format(spec)` producing ISO-8601 by default, honoring the user-supplied `strftime`-style format when present. Wrong/invalid format strings produce a clear usage error (never a panic).

**Rationale**: `chrono` is already a dependency (used by timestamps), its format strings follow the platform's `strftime` convention the spec intends, and error handling is `format` → `Result`.

**Alternatives considered**: Hand-rolled date formatting — rejected, reinvents a well-trodden wheel and risks format bugs.

### 6. How does JSON `response.body.path` extraction work?

**Decision**: Parse the captured response body with `serde_json::Value` and walk the dotted path segments (`body` → `[...]` or `.field`). A missing segment, wrong type, or non-JSON body yields `ExtractionFailure` with the offending path in the message.

**Rationale**: `serde_json` is already a dependency; array-index and dotted-field access are the two syntaxes the spec implies; the walk is pure and exhaustively testable.

**Alternatives considered**: Regex over the raw body — rejected, JSON has escaping; tree walking over `Value` is exact and cheap.

### 7. What happens with `$processEnv` / `$dotenv` at resolution time?

**Decision**: `$processEnv NAME` reads `std::env::var(NAME)` (populated from the extension's host environment — `shell-env` at startup); `$dotenv NAME` parses the workspace-root `.env` (RFC-compatible `KEY=VALUE` lines, `#` comments, optional quotes) into the resolver's env scope. Both are read at request time (fresh each dispatch).

**Rationale**: Spec (US3 AS5/AS6) makes both read-host values at execution time.

**Alternatives considered**: Capturing `shell-env()` on a single worktree and using it as the process-env snapshot — rejected as inconsistent across worktrees; `std::env::var` is the process view.

### 8. When is the response variable store cleared?

**Decision**: Per-file map (keyed by file id/URI), cleared **on file close** (new parse of a different buffer) and via an explicit `Clear Variables` slash command; values are never persisted to disk.

**Rationale**: US4 AS3/AS4 require discard on close and an explicit action; disk persistence is explicitly out of scope.

**Alternatives considered**: Session-scoped global store — rejected, leaks variables across unrelated files.

### 9. How is `${...}` (the `{{` syntax) distinguished from other text — e.g. template literals?

**Decision**: Tokenize `{{` … `}}` spans; anything inside a span is a candidate variable name or a `$` dynamic invocation (with optional space-separated args). Everything outside is literal text, including braces/spaces. Nested `{{` inside a value resolves recursively with a depth cap (default 10) and cycle detection via an in-progress set of names.

**Rationale**: The spec (FR-004) mandates exactly this scanning, recursion, and cycle handling; arg-splitting on whitespace gives `$randomInt 1 100` its two bound arguments ("wrong argument count" → usage error, per spec edge cases).

**Alternatives considered**: A hand-rolled recursive-descent parser per placeholder — unnecessary; a single scanner over the string with a small state machine serves all parts (URL, headers, body).

### 10. What precedence exactly do the four scopes follow, and how is it exposed?

**Decision**: Hard-coded order per FR-011, implemented as a chain of trait-like lookup closures in `VariableResolver::resolve` — consult **request scope (response variables) → dynamic generators → active environment then `.env` → process env**, returning the first hit with the scope name recorded (redacted) in the `ResolutionReport`. Undefined after the chain → the report entry is a failure with reason, and the executor blocks.

**Rationale**: FR-011 fixes the order; a chain makes each scope independently testable and keeps the report source granularity (needed for FR-010).

**Alternatives considered**: A single flat `HashMap` merge — rejected, loses per-scope provenance required by the report and the redaction rule.

## Technology Choices

| Choice | Selected | Alternatives Rejected |
|--------|----------|----------------------|
| Env file format | JSON (`environments.json`/`http-client.env.json`) + `.env` secondary | YAML (needs new dep), `.env` only (can't express named environments) |
| JSON walking | `serde_json::Value` tree walk | Regex over raw body |
| Date/time | `chrono` (existing dep) | Hand-rolled formatting |
| GUID/random | Clean-room format-level generator | `uuid`/`rand` crates (WASM constraints) |
| Base64 | ~30-line pure RFC-4648 encoder | `base64` crate |
| Active env persistence | In-memory per-launch (API constraint) | `KeyValueStore` (off-contract), sidecar file (Security) |
| Diagnostics | Blocking errors + panel warnings (no host API) | In-editor squiggles (impossible in 0.1.0) |

## Open Items (deferred to implementation)

- Confirm whether a future `zed_extension_api` bumps `KeyValueStore` or adds diagnostics; if so, a small follow-up swaps the in-memory/persistence and squiggle shims behind the already-planned interfaces.
- Confirm the exact `PWD` value in a multi-root workspace so the env-file fallback path is unambiguous (single-root assumption documented).
- Confirm `$datetime` default format string vs the platform's locale `%Y-%m-%dT%H:%M:%SZ` in tests (pinned to `%Y-%m-%dT%H:%M:%SZ`).

## Conclusion

All Phase 0 unknowns resolved with **zero new crate dependencies**. The resolver, generators, store, and auth all sit in `src/variables/` using only `zed_extension_api` host callouts plus existing `serde_json`/`chrono`. Two spec-level wishes (persistent active environment, in-editor diagnostics) are constrained by the pinned host API and delivered as documented deviations (in-memory fallback; blocking errors + panel warnings, diagnostic-ready `VariableIssue` list). Plan's Technical Context and Constitution Check reflect these decisions.
