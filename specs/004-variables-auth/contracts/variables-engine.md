# Contract: Variables Engine

**Feature**: `004-variables-auth`

The internal contract between the request parser, the variable resolver, and the executor. Resolution runs between parsing and dispatch; the report is rendered into the panel.

## Entry Point

```rust
// src/variables/resolver.rs
pub fn resolve(
    input: &str,
    scopes: &ResolutionScopes,   // response store, environment manager, dotenv, process env
) -> ResolutionResult           // { text: String, report: ResolutionReport }
```

`ResolutionScopes` carries the per-request scope stack (see precedence below); `ResolutionResult.failed()` is true when any variable was left unresolved — the executor blocks on that.

## Resolution Precedence (FR-011 — fixed)

| # | Scope | Source | Report kind |
|---|-------|--------|-------------|
| 1 | Request-scoped | `ResponseVariableStore` for the current file | `Response` |
| 2 | Dynamic system | `$` generators | `Dynamic` |
| 3a | Active environment | `EnvironmentManager.lookup` | `Environment` |
| 3b | Workspace `.env` | parsed `.env` map | `Dotenv` |
| 4 | Process environment | `std::env::var` | `ProcessEnv` |

First hit wins; after the chain, unresolved → failure entry with reason.

## Mapping Rules

### Placeholder scanning

- `{{var}}` → single lookup. `{{$gen args}}` → dynamic generator dispatch (white-space split args).
- Nested values resolve recursively, depth-capped (default 10); a name already in the in-progress set → `CycleDetected`.
- Everything outside `{{`…`}}` is verbatim; no brace escaping in this release.

### Dynamic variables (`dynamic.rs`)

| Key | Args (validated) | Output | Error on |
|-----|------------------|--------|----------|
| `$guid` | 0 | UUIDv4-format | – |
| `$timestamp` | 0 | `Utc::now().timestamp()` | – |
| `$datetime` | 0..1 format | ISO-8601 or `chrono` format | bad format or extra args |
| `$randomInt` | min max (both ints) | inclusive range | wrong count / non-integer |
| `$processEnv` | 1 name | `std::env::var` | count ≠ 1, name unset |
| `$dotenv` | 1 name | `.env` map lookup | count ≠ 1, name missing |

Dynamic values are the only sources that may display literally in reports (non-sensitive).

### Redaction (FR-009)

Every real environment/.env/process value entering a `ResolutionReport` or any log is rendered as `"***"`; only the variable *name* is shown. Enforced at the logging boundary and asserted by tests (SC-007).

## Error Mapping (`ExecutionError` — new variants in `error_handler.rs`)

| Condition | Variant | User message |
|-----------|---------|--------------|
| Undefined variable after chain | `UndefinedVariable(String)` | `Variable "{{name}}" is not defined in current environment.` |
| Cycle in nested resolution | `VariableCycle(String)` | `Circular variable reference involving "{{name}}".` |
| Depth cap exceeded | `VariableCycle` / `ResolutionFailed` | `Variable resolution exceeded depth {n}.` |
| Malformed env file | `InvalidEnvironmentFile(String)` | `Invalid environment file: {reason}.` |
| `@name = response.body.path` missing/non-JSON | `ExtractionFailure(String)` | `Not a valid JSON value at path "{path}".` |
| `@auth` references undefined/count-bad arg | `InvalidAuthDirective(String)` | `Invalid @auth directive: {reason}.` |

## Out of Bounds

- Does **not** mutate the parsed `HttpRequest` (produces a resolved copy for dispatch).
- Does **not** persist variables, reports, or active-environment to disk (see [`research.md`](../research.md) #2).
- Does **not** perform OpenAPI validation (future feature; resolver is the interception point).
- **Diagnostics are not published to the editor** — 0.1.0 has no diagnostic API; the report's `VariableIssue { line, col, message }` list is exposed for future consumers (documented deviation).
