# Architecture

High-level design of the zed-rest-client Zed extension.

## System Overview

```
User opens .http file in Zed
         │
         ▼
  ┌──────────────────────────────────────┐
  │  Zed Extension Host (WASI/Wasmtime)  │
  │                                      │
  │  ┌────────────────────────────────┐  │
  │  │  ZedRestClientExtension        │  │
  │  │  ├─ language_server_command    │──│─ kulala-ls (LSP)
  │  │  ├─ run_slash_command          │  │
  │  │  │   send-request / re-run     │  │
  │  │  │   cancel-request / save      │  │
  │  │  │   set-environment /          │  │
  │  │  │   clear-variables            │  │
  │  │  │   panel / check-tools        │  │
  │  │  ├─ panel_session (persistent)  │  │
  │  │  ├─ environment (env manager)   │  │
  │  │  └─ response_store (captures)   │  │
  │  └────────────────────────────────┘  │
  │                                      │
  │  ┌────────────────────────────────┐  │
  │  │  request_parser               │  │
  │  │  ├─ HttpRequest (auth, caps)  │  │
  │  │  ├─ FileContext               │  │
  │  │  ├─ parse_file()              │  │
  │  │  ├─ @name / @auth directives  │  │
  │  │  └─ cursor-aware lookup       │  │
  │  └────────────────────────────────┘  │
  │                                      │
  │  ┌────────────────────────────────┐  │
  │  │  variables (engine)            │  │
  │  │  ├─ resolver (scan/redact)     │  │
  │  │  ├─ environment (envs/.env)    │  │
  │  │  ├─ dynamic ($guid, ...)       │  │
  │  │  ├─ response_store (captures)  │  │
  │  │  └─ auth (@auth→Authorization) │  │
  │  └────────────────────────────────┘  │
  │                                      │
  │  ┌────────────────────────────────┐  │
  │  │  http (native engine)          │  │
  │  │  ├─ client (NativeHttpRequest) │  │
  │  │  ├─ executor (fetch)           │──│→ host http_client::fetch()
  │  │  └─ error (classify)           │  │
  │  └────────────────────────────────┘  │
  │                                      │
  │  ┌────────────────────────────────┐  │
  │  │  panel (response viewer)       │  │
  │  │  ├─ renderer                   │  │
  │  │  ├─ assets (ANSI)              │  │
  │  │  └─ session                    │  │
  │  └────────────────────────────────┘  │
  └──────────────────────────────────────┘
```

## Module Responsibilities

### `src/request_parser.rs` — HTTP File Parsing

**Purpose**: Parse `.http`/`.rest` file content into structured request objects and provide cursor-aware lookups.

**Key types**:
- `HttpMethod` — enum of supported HTTP methods (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS)
- `HttpRequest` — parsed request with method, URL, headers, body, line range, file_number, name, variables, ordered `captures`, and optional `auth` directive
- `HttpRequestBuilder` — builder pattern for constructing `HttpRequest`
- `FileContext` — parsed file with requests, separator indexes, cursor-based lookup methods
- `CursorPosition` — line/column pair for editor cursor

**Key functions**:
- `FileContext::parse_file(content)` — split at `###`, parse each block, assign file_numbers
- `FileContext::find_request_at_cursor(cursor)` — exact match by line range
- `FileContext::find_nearest_request(cursor)` — Manhattan distance fallback
- `FileContext::find_request_by_number(n)` — O(1) lookup by stable index
- `FileContext::find_separators(content)` — locate all `###` lines
- `FileContext::parse_request_block(lines, start)` — parse multi-line request block; strips `@name = response.body.*` captures and `@auth` directives
- `FileContext::parse_request_from_line(line, num)` — parse single request line
- `FileContext::parse_declaration_line(trimmed)` / `parse_auth_line(trimmed)` — directive scanners (private)

### `src/executor.rs` — Request Execution

**Purpose**: Execute parsed HTTP requests via the native engine (or legacy CLI fallback).

**Key types**:
- `RequestExecution` — tracks request, response, error, status (Pending/InProgress/Completed/Failed/Cancelled), timing, and the retained `resolution_report`
- `ExecutionStatus` — linear state enum (Pending → InProgress → Completed | Failed | Cancelled)

**Current state**: `execute()` is synchronous. It first resolves `{{ ... }}` placeholders across URL → auth → headers → body via `resolve_request()`; a failed variable **blocks** dispatch (never sends). It then converts to `NativeHttpRequest` and calls `execute_native_limited()` (the `http` engine). `execution_mode == "cli"` routes to the legacy `httpyac` path (`ToolNotInstalled` if absent). Successful responses trigger response-variable capture in the caller.

### `src/auth/` — Advanced Authentication Providers

**Purpose**: Native implementations of the four Feature 005 authentication schemes (FR-001–FR-012). All providers implement the shared `AuthProvider` trait and are constructed by `RequestExecution::build_auth_provider()` from a resolved `AuthConfig`, so the executor routes every scheme uniformly between variable resolution and HTTP dispatch.

**Key modules**:
- `provider.rs` — `AuthProvider` trait (`scheme_name`, `prepare(&mut NativeHttpRequest)` returning `AuthPreparation::{Ready, ChallengeAwaited}`, default `handle_challenge`), `DirectiveAuthProvider` (wraps Feature 4 `build_authorization_header` for basic/bearer/none)
- `config.rs` — `AuthConfig` enum (Digest / ClientCert / AwsSigV4 / AzureAd) parsed by `request_parser` into `HttpRequest::auth_config`
- `redactor.rs` — `CredentialRedactor`: `is_sensitive_header`, `redact_header`, `redact_text` (`***` funnel for every emission)
- `digest.rs` — `DigestAuthProvider` (RFC 7616, `qop="auth"` + `algorithm="MD5"`, monotonic `nc`, fresh cnonce, stale re-challenge)
- `client_cert.rs` — `ClientCertAuthProvider` (PKCS#12 via `pkcs12`/`cms`/`pkcs8`/`pkcs5`, PEM via `pem`; fail-fast load, algorithm-consistency check, `ClientIdentity` carried on the dormant TLS seam)
- `aws_sigv4.rs` — `AwsSigV4AuthProvider` (canonical request, string-to-sign, HMAC signing-key chain, header decoration)
- `aws_credentials.rs` — `AwsCredentials` + resolution chain inline → `AWS_*` env → `~/.aws/credentials` INI (FR-007)
- `azure_ad.rs` — `AzureAdAuthProvider` (client-credentials token fetch via native `http_client::fetch`, in-memory `AzureTokenCache` keyed `(tenant, client_id)`, conservative 300s expiry default)

**Integration points**: `RequestExecution::build_auth_provider` matches the resolved `auth_config`; `prepare` decorates the `NativeHttpRequest` in place; Digest's `ChallengeAwaited` path runs the 401 interception/retry in `digest_handshake` (challenge detected via `WWW-Authenticate` header — the 0.1.0 host exposes no status code). The shared `AzureTokenCache` is held on `ZedRestClientExtension` (T029). Mutual-TLS attach is a documented pending capability: `NativeHttpRequest::tls_client_identity` is a dormant seam until the host exposes client-TLS configuration.

### `src/variables/` — Variables & Auth Engine

**Purpose**: Resolve `{{ name }}` placeholders from scoped sources and build `Authorization` headers from `@auth` directives (FR-005–FR-012).

**Key modules**:
- `resolver.rs` — `resolve()`, `ResolutionScopes` (response store + file key + environment), `ResolutionReport`/`ResolutionEntry` (with redaction: environment-like sources render as `***` in `render()`), `VariableIssue` (diagnostic-ready shim, **not published** — the 0.1.0 host has no diagnostics API), `DEPTH_CAP = 10`, cycle detection
- `environment.rs` — `EnvironmentManager`: loads `environments.json`/`http-client.env.json` (+ `.env`) at workspace root via `load_environment_from_disk(roots, read)`; `set_active`/`active_name`; the `read` closure is a testable seam wired to `Worktree::read_text_file`
- `dynamic.rs` — clean-room generators `$guid`, `$timestamp`, `$datetime [fmt]`, `$randomInt min max`, `$processEnv NAME`, `$dotenv NAME` (WASM forbids uuid/rand crates)
- `response_store.rs` — per-file `CaptureDef`s and captured values (`extract_by_path` JSON tree-walk; dotted + `[n]`), `register_captures`/`capture_from_response`/`get`/`clear_file`/`clear_all`
- `auth.rs` — `AuthDirective` (Basic/Bearer/None), `build_authorization_header` (RFC-4648 base64, clean-room), `base64_encode`

**Interaction points**: `executor::resolve_request` orchestrates resolution + auth-header construction; `lib.rs` populates `ResolutionScopes` from the extension's `environment` and `response_store` mutexes and performs capture after each successful response; `request_parser` extracts `@name`/`@auth` lines.

### `src/http/` — Native HTTP Engine

**Purpose**: Perform actual HTTP I/O via the Zed host's HTTP client — no `reqwest`, no `tokio`, no external CLI required (constitution-compliant).

**Key modules**:
- `client.rs` — `NativeHttpRequest`, maps a parsed `HttpRequest` (7 supported methods; custom → `UnsupportedMethod`) into a `zed_extension_api::http_client::HttpRequest` via builder (redirect policy `FollowLimit(5)` or `NoFollow`)
- `error.rs` — `classify(&str)` maps raw host error strings to friendly `ExecutionError` variants (DNS, connection refused, TLS, timeout, invalid URL)
- `executor.rs` — `execute_native_limited(request, elapsed, id, body_limit)` calls `http_client::fetch()`, extracts the content-type, truncates oversized bodies, and builds an `HttpResponse` with `body_kind`

**Host decompression**: gzip/deflate/brotli are handled by the Zed host HTTP stack.

### `src/panel/` — Response Viewer

**Purpose**: Render responses into the terminal panel with ANSI styling.

**Key modules**:
- `renderer.rs` — `HttpResponseBodyKind` (Json/Xml/Html/Text/Binary), `render()`, ANSI JSON/XML/HTML highlighters, `Content-Type → kind` resolution
- `assets.rs` — ANSI constants and `painted()` helper
- `session.rs` — `ResponsePanelSession`, persistible last request/response/status across buffer edits

### `src/config.rs` — Runtime Settings

**Purpose**: Provide `EngineConfig` and `PanelConfig` with safe defaults (timeout 30s, follow redirects, tls verify, max body 10 MB) and default-fallback loading.

### `src/error_handler.rs` — Error Types

**Purpose**: Define typed errors for parsing and execution failures.

**Key types**:
- `RequestParseError` — InvalidMethod, InvalidUrl, InvalidHeader, MissingBody, InvalidSyntax, CursorNotOnRequest
- `ExecutionError` — ToolNotInstalled, ToolExecutionFailed, NetworkError, TimeoutError, InvalidResponseFormat, AuthorizationError, UnsupportedMethod, UndefinedVariable, VariableCycle, InvalidEnvironmentFile, ExtractionFailure, InvalidDynamicArgs, InvalidAuthDirective

### `src/response_formatter.rs` — Output Formatting

**Purpose**: Structure HTTP responses and terminal output for display.

**Key types**:
- `HttpResponse` — status code, status text, headers, `body_kind`, `truncated`, body, timing, request ID
- `OutputType` — Success, Error, Info, Warning
- `TerminalOutput` — content + type + timestamp for terminal display
- `ExecutionStatus` — linear state tracking for executions

### `src/lib.rs` — Extension Entry Point

**Purpose**: Register the extension with Zeds Extension API, wire slash commands and LSP.

**Key features**:
- `ZedRestClientExtension` implementing `zed_extension_api::Extension`, holding `Mutex<ResponsePanelSession>`, `Mutex<EnvironmentManager>`, and `Mutex<ResponseVariableStore>`
- `language_server_command()` — discovers `kulala-ls` via `worktree.which()`
- `run_slash_command()` — `send-request`, `re-run`, `cancel-request`, `save-response`, `set-environment`, `clear-variables`, `panel`, `check-tools`
- `environment_runtime()` — loads env files once per launch through `Worktree::read_text_file` (cached in memory; active selection per-launch per research.md #2)
- `register_extension!()` — macro entry point for WASM compilation

### `src/main.rs` — Thin Shim

Not used for WASM builds — prints a diagnostic message. Exists for local testing.

## Grammar & Syntax Highlighting

### Tree-sitter Grammar

| File                        | Purpose                        |
|-----------------------------|--------------------------------|
| `extension.toml`            | Declares `[grammars.http]` pinning `rest-nvim/tree-sitter-http` |
| `languages/http/config.toml`| Language definition: file extensions, grammar binding |
| `languages/http/highlights.scm` | Maps Tree-sitter nodes to Zed capture names for theming |
| `languages/http/injections.scm` | Embeds JSON/XML grammar inside body blocks |
| `languages/http/brackets.scm` | Bracket matching pairs |

### Grammar Architecture

```
rest-nvim/tree-sitter-http (JS → C → WASM)
         │
         │ Zed compiles to WASM via Wasmtime
         ▼
WASM parser for .http/.rest files
         │
         │ Tree-sitter queries (.scm files) bind nodes
         ▼
Zed theme applies colors via @capture names
```

## Language Server Integration

```
Zed Extension Host
    │
    │ language_server_command() → returns Command { "kulala-ls", ["--stdio"] }
    ▼
kulala-ls (Node.js LSP)
    │
    │ stdio JSON-RPC
    ▼
Zed displays completions in completion menu
```

The extension discovers `kulala-ls` using `worktree.which("kulala-ls")`. No binary bundling — tools must be user-installed on PATH.

## Formatter Architecture

```
User presses Save (or format_on_save triggers)
    │
    ▼
Zed reads buffer → pipes to stdin of external command
    │
    ▼
scripts/kulala-fmt-stdin (bash wrapper)
    │
    ├─ writes stdin to temp file
    ├─ runs: kulala-fmt format <tempfile>
    └─ cats temp file to stdout
         │
         ▼
Zed reads stdout → replaces buffer content (diff-based)
```

**Why a wrapper?** `kulala-fmt` operates on file paths, not stdin/stdout. The wrapper bridges this gap: it receives stdin from Zed, writes it to a temp `.http` file, runs `kulala-fmt format` on the temp file, and outputs the result to stdout. Zeds diff-based buffer update preserves cursor positions.

## Parser Enhancements (Phase 2)

### `parse_file()` — Multi-Request Parsing

Replaces the single-request `parse_request_from_line()` as the primary entry point:

1. Find all `###` separator lines
2. Split content into blocks at separators
3. Trim leading whitespace from each block
4. Delegate to `parse_request_block()` for each non-empty block
5. Assign sequential `file_number` (0-indexed, stable across re-parses)
6. Skip malformed blocks with `eprintln!` warning

### `file_number` — Stable Request Index

Each `HttpRequest` carries a `file_number: usize` field. Assigned during `parse_file()` by position order (top to bottom). Stable across re-parses — same content always produces same file_number assignments.

### `separator_indexes` — Separator Mapping

`HashMap<usize, usize>` mapping `###` line numbers to the `file_number` of the request that follows. Used by cursor-aware execution to resolve `###`-line cursor positions to the correct request.

### Cursor-Aware Resolution Strategy

```
1. find_request_at_cursor(cursor) → first choice (exact line range match)
2. find_nearest_request(cursor) → fallback (Manhattan distance)
3. separator_indexes → resolve `###` line to following request
4. "No requests found" → user-facing message if requests is empty
```

## Data Flow: Send Request

```
Cursor Position in Editor (line, column)
    │
    ▼
FileContext::from_content(path, content, language) → parse_file(content) → Vec<HttpRequest>
    (each request carries ordered @name captures + optional @auth directive)
    │
    ▼
run_slash_command("send-request")
    │
    ├─ environment_runtime()                       (load env files once, cached)
    ├─ response_store.register_captures(file_key, request.capture_defs())   (every request)
    ▼
for each parsed request:
    RequestExecution::new(request)
        ├─ panel_session.begin(request)         → InProgress
        ├─ execute("native", body_limit, scopes)
        │     ├─ resolve_request()              → URL → auth → headers → body
        │     │     ├─ resolve(..., scopes)     {{ name }} substitution (+ redaction)
        │     │     ├─ build_authorization_header(@auth) → Authorization
        │     │     └─ failed variable → BLOCK (never dispatched) + report
        │     ├─ NativeHttpRequest::try_from → into_zed_request()
        │     │     └─ http_client::fetch(&zed_request)   (host-side I/O)
        │     │            └─ classify(raw) on Err → ExecutionError
        │     └─ execute_native_limited(...) → HttpResponse{body_kind, truncated}
        └─ on success:
              ├─ response_store.capture_from_response(file_key, body)  (extract @name values)
              └─ panel_session.complete(response) / fail(err)
    │
    ▼
panel::renderer::render(response, &PanelRenderOptions) → ANSI text
    │
    ▼
SlashCommandOutput → shown in the editor/terminal panel
```

## Design Decisions

1. **No binary bundling** — Tools must be user-installed. Extensions in Zeds Wasm sandbox cannot bundle or download native binaries. The `Extension` trait provides `worktree.which()` for PATH discovery.

2. **TDD mandate** — All `.rs` file changes require RED (failing test) before GREEN (implementation). Non-Rust artifacts (.scm, .toml, .sh, .md) are exempt.

3. **Native HTTP execution via host client** — The engine uses `zed_extension_api::http_client::fetch()`, performed by the Zed host on the extension's behalf. This avoids `reqwest`/`tokio` (which cannot spawn threads in the WASM sandbox) and removes the previous `httpyac` external-tool dependency (resolving the Phase 1/2 constitution violation).

4. **Terminal-panel response viewer** — Responses render into the terminal panel with ANSI styling (a transparent `SlashCommandOutput`). A fully interactive non-terminal webview panel and interactive JSON tree are deferred pending a stable Zed view/webview API.

5. **Host-mediated timeout boundary (FR-011)** — `http.timeoutMs` is read from settings into `EngineConfig` (default `30_000`), but the 0.1.0 host `http_client::fetch()` exposes **no per-request timeout field** (`http-request` carries only method, url, headers, body, redirect-policy). Timeouts are therefore enforced and surfaced by the Zed host runtime; the engine maps raw host timeout/deadline errors to `ExecutionError::TimeoutError` via `http::error::classify`. `timeoutMs` is accepted and reserved so a future host API can honor it, and remains part of the configured surface documented in `contracts/configuration.md`.

6. **Formatter wrapper** (constitution violation, justified) — Formatting uses a bash wrapper script (`kulala-fmt-stdin`). This is necessary because the extension cannot spawn processes and `kulala-fmt` does not support stdin/stdout.

7. **No format_provider API** — Zed extensions have no programmatic formatter API. Formatting is a user configuration setting (in `settings.json`) using the external formatter model.

8. **No completion_provider API** — Zed extensions have no programmatic completion API. Completions are provided through an LSP server (`kulala-ls`).

9. **Grammars compile to WASM** — Tree-sitter grammars are compiled to WebAssembly by Zed at load time. The extension declares the grammar repository and pin in `extension.toml`.

10. **Variables resolved before dispatch** (FR-005) — `resolve_request()` runs over URL, auth, headers, and body before any conversion or I/O. Undefined/circular/dynamic-arg failures block the request and render a redacted report; this substitutes for the in-editor squiggles the 0.1.0 host API cannot publish (documented deviation, see `specs/004-variables-auth/plan.md`).

11. **Redaction at the reporting boundary** (FR-009) — environment/.env/process values resolve to their real text internally, but `ResolutionReport::render()` shows `***` for environment-like kinds; only dynamic values display literally. The transient `Authorization` header is rebuilt per request and never logged.

12. **Active-buffer capture key** (US4) — slash commands receive buffer content but no path in this API version, so response captures are keyed by a constant `ACTIVE_BUFFER_VAR_KEY` (research.md #8; one buffer active at a time).

13. **Clean-room generators** (US3) — `$guid`/`$randomInt` implement format-level generators (UUIDv4 layout, bounded LCG over time+counter) because the WASM sandbox forbids the presence of the `uuid`/`rand`/`getrandom` crates (#3 in research.md); `$datetime` uses `chrono` strftime (default ISO-8601 `%Y-%m-%dT%H:%M:%SZ`); `$processEnv`/`$dotenv` read process/`.env` maps.

## Extension Manifest

```toml
# extension.toml
id = "zed-rest-client"
name = "Zed Rest Client"
version = "0.1.0"
schema_version = 1
authors = ["..."]
description = "HTTP client extension for Zed - edit and execute HTTP requests in .http/.rest files"
repository = "..."

[grammars.http]
repository = "https://github.com/rest-nvim/tree-sitter-http"
commit = "<pinned>"

[language_servers.kulala-ls]
name = "Kulala LS"
languages = ["HTTP"]
```