# Changelog

All notable changes to the zed-rest-client Zed extension.

## [1.1.0](https://github.com/LunaticConglomerateLLC/zed-rest-client/compare/v1.0.0...v1.1.0) (2026-08-06)


### Features

* add multi-request parsing, autocompletion, and formatting ([6c68c7c](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/6c68c7c96c9b9f44202e2b8b1a79162298ecfe88))
* Add new scripts and templates for feature development workflow ([388381f](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/388381fb93d1099fbc84a71ac389402b92de97aa))
* add variables system and core authentication (Basic/Bearer) ([#2](https://github.com/LunaticConglomerateLLC/zed-rest-client/issues/2)) ([a362bd5](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/a362bd565662376b94cdd1a50316e0fe70bc9af7))
* **auth:** advanced authentication — Digest, client certs, AWS SigV4, Azure AD ([#3](https://github.com/LunaticConglomerateLLC/zed-rest-client/issues/3)) ([09aa580](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/09aa5800a8d35481a9b572c9cec86432f9dccedc))
* implement native HTTP engine and dedicated response viewer ([8c50801](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/8c50801eaf26ee48ae7bcb2522e51a6d5a1b67c6))

## 0.5.0 — 2026-08-06

### Added

- **Advanced authentication** (Feature 005) — four new native auth schemes behind the shared `AuthProvider` seam (`src/auth/`)
  - **RFC 7616 Digest** — `@auth digest` intercepts the `WWW-Authenticate: Digest` challenge and auto-retries with `qop="auth"` + `algorithm="MD5"`, fresh cnonce and monotonic `nc` per nonce, stale-nonce re-challenge (SC-001)
  - **Mutual TLS client certificates** — `@cert <path>` + optional `@cert-pass {{var}}`; PKCS#12 (`.pfx`/`.p12`) and PEM identities with fail-fast validation (missing file, wrong passphrase, missing private key, key/cert algorithm mismatch) carried on a dormant engine attach seam (SC-002)
  - **AWS Signature V4** — `@aws-sign-v4 <region> <service> [profile]` signs requests for `s3`/`execute-api`/`dynamodb` (canonical request, HMAC signing-key chain, `x-amz-content-sha256` for s3, `x-amz-security-token` for session credentials); credential resolution inline → `AWS_*` env → `~/.aws/credentials` honoring `AWS_PROFILE` (SC-003)
  - **Azure AD client credentials** — `@azure-ad <tenant> <client_id> <client_secret> [scope]` fetches an OAuth2 token and injects `Authorization: Bearer`; tokens cached in-memory keyed `(tenant, client_id)` with conservative 300s expiry default (SC-004)
- **Credential redaction** — `CredentialRedactor` funnels every log/error emission through `***` so raw secrets never appear (SC-006)
- **Five new error variants** — `UnsupportedDigestChallenge`, `DigestAuthFailed`, `ClientCertError`, `AwsCredentialError`, `TokenFetchError`
- **Platform notes** — project-wide line coverage raised to 92.31% (`cargo llvm-cov --all-targets --fail-under-lines 90`), with every `src/auth/` module ≥90%

## 1.0.0 (2026-08-03)


### Features

* add multi-request parsing, autocompletion, and formatting ([6c68c7c](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/6c68c7c96c9b9f44202e2b8b1a79162298ecfe88))
* Add new scripts and templates for feature development workflow ([388381f](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/388381fb93d1099fbc84a71ac389402b92de97aa))
* add variables system and core authentication (Basic/Bearer) ([#2](https://github.com/LunaticConglomerateLLC/zed-rest-client/issues/2)) ([a362bd5](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/a362bd565662376b94cdd1a50316e0fe70bc9af7))
* implement native HTTP engine and dedicated response viewer ([8c50801](https://github.com/LunaticConglomerateLLC/zed-rest-client/commit/8c50801eaf26ee48ae7bcb2522e51a6d5a1b67c6))

## [0.4.0] — 2026-08-03

### Added

- **Variables engine** (`src/variables/`) — `{{ name }}` placeholders resolved across URL, headers, body, and `@auth` directive before dispatch
  - **Environments** — `environments.json` / `http-client.env.json` at the workspace root, switchable via `Set Environment` (active name shown in `Check Tools`); active selection kept in memory per launch (0.1.0 host has no persistence surface)
  - **`.env` support** — workspace-root `.env` key-value file parsed (comments, quotes, `export` prefix)
  - **Resolution order (FR-011)** — response captures → active environment → `.env` → process environment (first hit wins), with per-entry provenance logged in a resolution report
  - **Dynamic generators** — `$guid` (UUIDv4), `$timestamp`, `$datetime [fmt]`, `$randomInt min max`, `$processEnv NAME`, `$dotenv NAME` (clean-room WASM-safe generators)
  - **Blocking on failure** — undefined/circular/dynamic-arg variables block execution with a redacted report (instead of in-editor squiggles; the 0.1.0 host API has no diagnostics surface)
  - **Redaction (FR-009)** — environment-like values render as `***` in reports; the transient `Authorization` header is never logged
- **Response variable capture (US4)** — `@name = response.body.path` declarations extract JSON values (`field`, `arr[0].field`) after successful responses; referenced with `{{ name }}` in later requests; cleared via `Clear Variables`
- **Auth directives (US5)** — `@auth basic <user> <pass>` → `Authorization: Basic base64(user:pass)`, `@auth bearer <token>` → `Authorization: Bearer <token>`, `@auth none` to suppress; user-written `Authorization` wins
- **New slash commands** — `set-environment`, `clear-variables`
- **New error variants** — `UndefinedVariable`, `VariableCycle`, `InvalidEnvironmentFile`, `ExtractionFailure`, `InvalidDynamicArgs`, `InvalidAuthDirective`
- **`VariableIssue`** — diagnostic-ready shim (unresolved entries with line/column), held for a future host diagnostics API

### Changed

- `RequestExecution::execute` resolves variables before dispatch (blocking on failure) and retains the resolution report for rendering
- `HttpRequest` gained ordered `captures` and optional `auth` fields (parser strips `@name`/`@auth` lines)
- `.gitignore` now ignores `environments.json` / `http-client.env.json`

### Known Limitations

- In-editor squiggle diagnostics are not supported by the 0.1.0 host API — unresolved variables surface as terminal-panel errors + redacted report
- Response-variable captures are keyed to the single active buffer (slash commands carry content, not paths)

## [0.3.0] — 2026-08-02

### Added

- **Native HTTP execution engine** (`src/http/`) — execute requests via Zed's host HTTP client (`zed_extension_api::http_client::fetch`)
  - Supported methods: GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS
  - No `reqwest`/`tokio` and **no external CLI required**
  - Automatic response decompression (gzip/deflate/brotli) handled by the host
  - Body truncation above a configurable cap (default 10 MB)
  - Friendly error classification (DNS, connection refused, TLS, timeout, malformed URL) via `src/http/error.rs`
  - Legacy `httpyac`-CLI fallback retained behind `execution_mode = "cli"`
- **Response panel** (`src/panel/`) — render responses into the terminal panel
  - Color-coded status line (2xx green, 3xx yellow, 4xx/5xx red)
  - Header rows, response timing, and body with ANSI syntax highlighting
  - `HttpResponseBodyKind` (Json/Xml/Html/Text/Binary) resolved from Content-Type
  - Human-readable binary placeholder instead of raw bytes
- **Persistible panel session** (`ResponsePanelSession`) — survives buffer edits while working
- **New slash commands**: `send-request`, `re-run` (resends last request), `cancel-request` (no-op if idle), `save-response` (timestamped filename + body for saving), `panel` (session state)
- **Units/settings** in `src/config.rs` (`EngineConfig`, `PanelConfig`) with default-fallback loading
- **Runtime settings wiring** — `http.*` settings (`executionMode`, `timeoutMs`, `followRedirects`, `tlsVerify`, `maxBodyBytes`) are read from `zed-rest-client` LSP settings into `EngineConfig` at dispatch (`EngineConfig::from_settings`), falling back to defaults when absent/invalid; a `[settings]` schema documents them in `extension.toml`
- **Execution mode** — new `ExecutionMode` (`Native`/`Cli`) drives `executionMode = "cli"` CLI fallback dispatch through the executor

### Changed

- `RequestExecution::execute` switched from an async placeholder to a synchronous native executor
- `RequestExecution::execute` records `Failed` status + stored error on conversion/CLI/network error paths (was left `InProgress`)
- `HttpResponse` gained `body_kind` and `truncated` fields (with builder setters)
- Execution no longer depends on `httpyac` by default

### Known Limitations

- Response status code is best-effort (0.1.0 host API does not expose it; reports 200/OK)
- A non-terminal webview response panel is deferred pending a stable Zed view/webview API
- No raw filesystem write API in 0.1.0 — Save Response emits the body + filename for writing

## [0.2.0] — 2026-07-31

### Added

- **Syntax highlighting** for `.http` and `.rest` files using `rest-nvim/tree-sitter-http` grammar
  - HTTP methods (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS)
  - URLs
  - Header names and values
  - Comments
  - Request separators (`###`)
  - JSON, XML, and GraphQL body highlighting via syntax injection
  - Bracket matching for `{}`, `[]`, `()`, `<>`
- **Multi-request file parsing** with `###` separator support
  - `FileContext::parse_file()` splits content into individual request blocks
  - Stable `file_number` assignment (0-indexed, stable across re-parses)
  - Malformed blocks skipped with warning (no panics)
  - `separator_indexes` mapping for cursor-on-separator resolution
- **Cursor-aware request execution**
  - `FileContext::find_request_at_cursor()` — exact line range match
  - `FileContext::find_nearest_request()` — Manhattan distance fallback
  - "No requests found" user-facing message for empty files
- **Autocompletion** via `kulala-ls` LSP integration
  - HTTP methods, headers, MIME types, HTTP versions, URL schemes
  - Automatic discovery via `worktree.which("kulala-ls")`
  - Graceful fallback when `kulala-ls` is not installed
  - Built-in word completion still works without LSP
- **Formatting** via `kulala-fmt` with stdin/stdout wrapper bridge (`scripts/kulala-fmt-stdin`)
  - User-configured in Zed `settings.json` with external formatter model
  - Format on save support
- **Check Tools command** — verify httpyac, kulala-ls, kulala-fmt availability
- **Send Request command** — cursor-aware execution wired from editor to parser to executor
- **`language_server_command()`** in extension trait implementation
- Replaced placeholder Clippy lint with `#![deny(clippy::all)]` (removed overly strict pedantic)

### Changed

- Grammar registration now pins `rest-nvim/tree-sitter-http` in `extension.toml`
- Language config migrated from `languages/http.toml` to `languages/http/config.toml` (Zed convention)
- `HttpRequest` now includes `file_number: usize` field for stable indexing
- `FileContext` now supports auto-parsing via `from_content()` constructor
- `HttpRequestBuilder` updated with `file_number()` setter

### Known Limitations

- `kulala-fmt` wrapper writes to a temporary file (not purely stdin/stdout)
- Grammar requires a full Zed restart after first install for Tree-sitter to compile
- Response display in terminal panel not yet implemented (coming in a future release)
- No keyboard shortcuts by default — users must bind in `keymap.json`

## [0.1.0] — 2026-07-24

### Added

- Initial extension scaffolding (extension.toml, Cargo.toml, src/)
- Data model entities: HttpRequest, HttpResponse, HttpMethod, RequestParseError, ExecutionError, RequestExecution, ExecutionStatus, CursorPosition, FileContext, TerminalOutput, OutputType
- HTTP request parser with `###` separator detection
- Cursor-to-request mapping (line range match + nearest neighbor)
- Error handler types with Display implementations and user-friendly messages
- Response formatter for terminal output
- Language scaffold for `.http`/`.rest` files (highlights.scm placeholder)
- 48 unit tests covering all data model entities, parsing, and error handling
- Builder pattern for HttpRequest construction via HttpRequestBuilder
