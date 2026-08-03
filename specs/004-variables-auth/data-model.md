# Data Model: Variables System & Core Authentication

**Feature**: `004-variables-auth`
**Phase**: 1 (design)
**Date**: 2026-08-02

> This document defines the entity types, fields, relationships, validation rules, and state transitions for the feature. It extends the Feature 001-003 entities (`HttpRequest` gains `name`/`@auth` parsing; `HttpResponse` is consumed for extraction; `ExecutionStatus` unchanged).

## Entities

### 1. Environment (NEW — `src/variables/environment.rs`)

A named set of key-value definitions loaded from the workspace-root environment file.

| Field | Type | Notes |
|-------|------|-------|
| `name` | `String` | e.g. `dev`, `staging`, `prod` |
| `values` | `HashMap<String, String>` | Raw (unresolved) key-value pairs |

**Relationships**: A file (JSON `{"name": {...pairs}}`) yields zero or more `Environment`s. Exactly one is *active* at a time (or *None* = "No Environment" mode, FR-003).

### 2. EnvironmentManager (NEW — `src/variables/environment.rs`)

Owns loading and active selection of environments.

| Field | Type | Notes |
|-------|------|-------|
| `environments` | `HashMap<String, Environment>` | Loaded from parsed file |
| `active` | `Option<String>` | Active env name; `None` = "No Environment" |
| `dotenv_values` | `HashMap<String, String>` | Parsed `.env` (secondary source) |
| `file_source` | `FileSource` | Which file was loaded (`environments.json`, `http-client.env.json`, none) |

**State transitions** (`SelectEnvironment`):
```
Idle ──[load file]──► Loaded(Active=None)
Loaded ──[set-active(name in environments)]──► Loaded(Active=Some(name))
Loaded ──[no-env mode]──► Loaded(Active=None)
```
Malformed file → `InvalidEnvironmentFile` error surfaced at *Dispatch-time*; missing file → ignored (fallback to process env only), per spec edge case.

### 3. VariableResolver (NEW — `src/variables/resolver.rs`)

Resolves `{{...}}` placeholders in a string, recursively, per the fixed FR-011 precedence.

| Field | Type | Notes |
|-------|------|-------|
| `depth_cap` | `u32` | Default 10 — recursion bound |
| `scope_chain` | `Vec<Box<dyn Lookup>>` | Request scope → dynamic → env/`.env` → process env |

**Inputs**: raw string (URL, header value, or body), plus a per-request scope stack.
**Outputs**: `ResolutionResult { text, report }`.

**State transitions / cycle detection**: resolution visits a set of names in progress; revisiting a name → `CycleDetected(name)` error (never an infinite loop).

### 4. ResolutionReport (NEW — `src/variables/resolver.rs`)

Per-execution outcome of variable lookup (FR-010).

| Field | Type | Notes |
|-------|------|-------|
| `entries` | `Vec<ResolutionEntry>` | One per referenced variable |
| `failed` | `bool` | True if any entry failed |

**ResolutionEntry**:

| Field | Type | Notes |
|-------|------|-------|
| `name` | `String` | Variable name |
| `kind` | `VariableKind` | `Environment`, `Response`, `Dynamic`, `ProcessEnv`, `Dotenv` |
| `resolved` | `bool` | Success |
| `display_value` | `String` | **Redacted** — `"***"` when the source is environment-like, or by policy |
| `reason` | `Option<String>` | Failure reason (undefined, cycle, path missing, usage error) |
| `line` / `col` | `Option<(usize, usize)>` | Source location for issue reporting |

### 5. DynamicGenerator (NEW — `src/variables/dynamic.rs`)

Produces request-time values for the six `$` variables.

| Variant | Input | Output |
|---------|-------|--------|
| `$guid` | none | UUIDv4-format (host-provided pseudo-random) |
| `$timestamp` | none | Unix epoch seconds |
| `$datetime [fmt]` | optional `strftime` format | ISO-8601 (`%Y-%m-%dT%H:%M:%SZ`) or formatted |
| `$randomInt min max` | two ints | `u32` in `[min, max]` inclusive |
| `$processEnv NAME` | one string | `std::env::var(NAME)` value |
| `$dotenv NAME` | one string | Value from `.env` map |

**Validation**: wrong argument count or non-integer bounds → `InvalidDynamicArgs(key, usage)`; `datetime` bad format → usage error.

### 6. ResponseVariableStore (NEW — `src/variables/response_store.rs`)

Per-file (`file_id` keyed) map of captured response variables.

| Field | Type | Notes |
|-------|------|-------|
| `stores` | `HashMap<String, HashMap<String, String>>` | file URI → name → value |
| `captures` | `HashMap<file_id, Vec<CaptureDef>>` | Declared `@name = response.body.path` lines per file, ordered |

**State transitions**:

```
FileOpened → store empty
ParseFile → captures registered (declaration lines, in source order)
Dispatch success → for each CaptureDef, extract from response; insert on success
```

**Clear** on file close (store removed) or `Clear Variables` command; extraction failure (missing path/non-JSON) reported per FR-012, does not clear prior captures.

### 7. AuthenticationScheme (NEW — `src/variables/auth.rs`)

The declared authorization mode of a request.

| Variant | Fields | Notes |
|---------|--------|-------|
| `None` | — | no `Authorization` header |
| `Basic { username, password }` | strings (may be `{{var}}` refs pre-resolution) | encoded at dispatch: `Basic base64(user:pass)` |
| `Bearer { token }` | string | `Bearer <resolved token>` |

**Relationships**: Produced either by an explicit `@auth basic ...` / `@auth bearer ...` line (T7) parsed into the request, or inferred… **never inferred** — the header path (`Authorization: Basic {{u}}:{{p}}`) is simply sent as a normal header once resolution runs. The `@auth` directive only elaborates equivalent header text at parse time. Undefined credentials referenced by `@auth` block execution (US5 AS4).

### 8. HttpRequest (extended — `src/request_parser.rs`)

New fields added by this feature:

| Field | Type | Notes |
|-------|------|-------|
| `auth: Option<AuthenticationScheme>` | `Option<AuthDirective>` | **NEW** — set by `@auth` parsing |
| `variables` / captured decls | (existing fields) | `@name = response.body.path` declaration lines are surfaced via a new accessor (see contracts) rather than the existing unused `variables: HashMap` |

`name: Option<String>` unchanged (existing `@name` annotation is a request label, distinct from response-variable capture).

## Validation Rules

- **Environment file**: must be valid JSON, root object; each value a string map; malformed → `InvalidEnvironmentFile` at dispatch (clear error, never panic, fallback "No Environment").
- **Placeholder syntax**: `{{name}}` / `{{$gen args}}`; unresolved → blocked; cycles → error; depth cap exceeded → error.
- **Precedence (FR-011)**: request scope → dynamic → env → `.env` → process env.
- **Redaction (FR-009)**: environment-like sources render as `"***"` in reports/logs; only dynamic values (guid/timestamp/randomInt — non-sensitive) may show literal.
- **Auth**: Basic is ASCII `user:pass`; non-ASCII input is an error (single-byte base64 constraint). Header-path credentials resolve like any other `{{var}}`.
- **Extraction**: `response.body.path` on non-JSON/missing path → `ExtractionFailure(path)`.

## State Transitions

### Request dispatch lifecycle (response variables)

```
Parse file ──► Requests + capture defs + auth directives
  │
  ▼
Resolve URL/headers/body (per request) ──blocked if any entry failed──► Dispatch (native engine)
  │
  ▼
On 2xx/body-pending: extract response.body.path for each def ──► store updated
```

### ExecutionStatus (unchanged from Features 001-003)

`Pending ─► InProgress ─► Completed` / `Failed` / `Cancelled` — unchanged; blocked undefined-variable requests simply fail before `InProgress` (status `Failed` with `UndefinedVariable` error).

## Color-Coding — immutable mappings (unchanged)

No new color-coding for this feature beyond Feature 003's status-color mapping; the resolution report is rendered as plain terminal text (redacted), `@name` warnings in yellow.
