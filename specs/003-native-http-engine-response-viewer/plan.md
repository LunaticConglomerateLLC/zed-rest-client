# Implementation Plan: Native HTTP Execution Engine & Integrated Response Viewer

**Branch**: `003-native-http-engine-response-viewer` | **Date**: 2026-08-01 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/003-native-http-engine-response-viewer/spec.md`

## Summary

Replace the current CLI-delegated HTTP execution path with a native Rust HTTP engine (`reqwest` + `tokio`) built directly into the extension. Introduce a dedicated response panel rendered via an LSP-triggered local web server with an HTML/JS-based viewer that provides syntax highlighting, an interactive JSON tree, and one-click actions (cancel, save, re-run). This feature directly resolves the two Phase 1/2 constitution violations (external tool delegation, no native execution) and marks the extension's transition to a fully self-contained HTTP client.

## Technical Context

**Language/Version**: Rust 1.75+ (Zed extension requirement, WASM compilation target)

**Primary Dependencies**:
- `zed_extension_api` 0.1 (existing) — provides built-in `http_client::fetch()` for native HTTP execution (no `reqwest`/`tokio` needed)
- `serde` 1.0, `serde_json` 1.0, `chrono` 0.4, `anyhow` 1.0, `thiserror` 1.0 (existing)
- **No new crate dependencies required** — the native HTTP engine uses `zed_extension_api::http_client::fetch()`, which delegates I/O to the Zed host runtime via WIT bindings. The WASM sandbox cannot spawn OS threads, so `tokio`/`reqwest` are ruled out (see research.md). Compression (gzip/deflate/brotli) is handled by the Zed host's HTTP stack.
- **Response panel**: Rendered to Zed's terminal panel via `zed::SlashCommandOutput`/task output with ANSI styling (Phase 3 primary). A rich interactive webview path is deferred until Zed ships a stable View API — see `research.md` "Response Panel Rendering"

**Storage**: N/A (response data is transient in-memory; no persistence layer needed)

**Testing**: `cargo test` with existing ~36 unit tests; new tests for native engine (request construction, response parsing, error handling) targeting ≥90% coverage on the new `http` module

**Target Platform**: Zed editor (WASM extension; rendering to Zed's terminal panel)

**Project Type**: Zed editor extension (desktop editor plugin)

**Performance Goals**:
- Request dispatch to response receipt within 5 seconds (excluding network latency)
- Cancel in-flight request within 1 second of user action
- Response panel render within 500ms of response arrival

**Constraints**:
- WASM sandbox prohibits OS threads, raw TCP sockets, and direct process spawning — all I/O must go through `zed_extension_api` host callouts
- The extension must continue to work when no external CLI tools are installed
- Response body display must handle up to 10MB payloads without crashing
- All HTTP errors must produce user-friendly messages (no raw error strings leaking)
- `http_client::fetch()` is synchronous from the extension's perspective; long-running requests block the extension thread, so timeout handling must rely on the fetch API's timeout support or a wrapper strategy

**Scale/Scope**: Single-developer tool; files typically <1,000 lines with <100 request blocks; response bodies up to 10MB

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

### Spec-First Execution

- **CONSTITUTION REQUIREMENT**: All request logic must be derivable from or verifiable against an OpenAPI specification
- **PLAN STATUS**: ⚠️ POTENTIAL VIOLATION (carried from Phases 1 & 2) — This feature adds native HTTP execution but does not introduce OpenAPI validation
- **MITIGATION**: The `HttpRequest` data model already supports the concept of methods, URLs, headers, and bodies that map to OpenAPI operation types. When OpenAPI integration is added in a future feature, the native engine's request construction path will be the integration point. No refactoring will be needed — the engine's `execute(request: HttpRequest)` signature is spec-agnostic and ready for validation middleware.

### Native Zed Integration

- **CONSTITUTION REQUIREMENT**: Prioritize native Rust execution over delegating to external CLIs; httpYac/kulala_cli are transitional only
- **PLAN STATUS**: ✅ **NOW COMPLIANT** — This feature directly resolves the Phase 1/2 violation. The native execution path uses `zed_extension_api::http_client::fetch()`, which performs HTTP I/O on the Zed host side (no external CLI delegation, no `reqwest`/`tokio`). CLI fallback mode is retained as a configurable option but native execution is the default.
- **POST-DESIGN NOTE**: The response panel renders to the terminal panel with ANSI formatting (Phase 3 primary), not an external web server. This avoids WASM thread/TCP limitations documented in research.md. As a temporary UI compromise (not an HTTP-execution delegation), it is recorded under Complexity Tracking.

### Zero-Compromise Quality

- **CONSTITUTION REQUIREMENT**: 90% test coverage, comprehensive error handling, documentation updates, TDD mandate
- **PLAN STATUS**: ✅ COMPLIANT — New `http` engine module will follow Red-Green-Refactor cycle. Unit tests for request construction, response parsing, and error handling. Error handling covers 6 failure modes (DNS, connection refused, timeout, SSL, malformed URL, HTTP protocol errors). All documentation files (README, USAGE, ARCHITECTURE, CHANGELOG) will be updated per "Docs or it didn't happen" policy.

## Project Structure

### Documentation (this feature)

```text
specs/003-native-http-engine-response-viewer/
├── plan.md              # This file (/speckit.plan command output)
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output (HTTP engine interface, web server API)
└── tasks.md             # Phase 2 output (/speckit.tasks command - NOT created by /speckit.plan)
```

### Source Code (repository root)

```text
# Zed Extension Structure
src/
├── lib.rs                  # Extension registration + commands (ENHANCED)
├── main.rs                 # Entry point shim (unchanged)
├── request_parser.rs       # HTTP request parsing (minor updates for native engine)
├── executor.rs             # REWRITTEN: native http_client::fetch() replacing httpYac delegation
├── response_formatter.rs   # ENHANCED: add response panel rendering types
├── error_handler.rs        # ENHANCED: add DNS, SSL, HTTP protocol error variants
├── http/                   # NEW: native HTTP engine module
│   ├── mod.rs              # Module declarations
│   ├── client.rs           # http_client::HttpRequest builder, configuration, method mapping
│   ├── executor.rs         # Request dispatch with timeout, error mapping
│   └── error.rs            # HTTP-specific error types and user-friendly messages
├── panel/                  # NEW: response panel module
│   ├── mod.rs              # Module declarations
│   ├── renderer.rs         # Response → formatted output (terminal or webview-ready)
│   └── assets.rs           # Inline CSS/JS for syntax highlighting and JSON tree (if webview path)
└── config.rs               # NEW: configuration types (timeout, fallback mode, etc.)

tests/
├── mod.rs                  # Test module declarations (unchanged)
├── unit/
│   ├── mod.rs              # Unit test module
│   ├── request_parser_test.rs  # Update for native engine integration
│   ├── executor_test.rs        # NEW: native engine executor tests
│   ├── error_handler_test.rs   # ENHANCED: new error variant tests
│   ├── http_client_test.rs     # NEW: HttpRequest construction tests
│   ├── http_executor_test.rs   # NEW: dispatch & timeout tests
│   ├── http_error_test.rs      # NEW: HTTP error type tests
│   ├── panel_renderer_test.rs  # NEW: response rendering tests
│   ├── config_test.rs          # NEW: configuration tests
│   └── response_formatter_test.rs  # (unchanged)
├── integration/
│   ├── mod.rs              # Integration tests
│   └── native_execution_test.rs # NEW: E2E native request → response display
└── contract/
    └── mod.rs              # Contract tests

extension.toml              # Extension manifest (ENHANCED: config schema)
Cargo.toml                  # Dependencies (no new crates — uses built-in http_client)
```

**Structure Decision**: Standard Zed extension structure with two new module directories: `src/http/` for the native engine (backed by `zed_extension_api::http_client`) and `src/panel/` for the response viewer. The existing `executor.rs` is rewritten to use the native engine while retaining a CLI fallback path. Configuration is extracted into its own module (`config.rs`) to support the user-configurable timeout and fallback mode. No new crate dependencies are added — the HTTP engine uses the built-in `http_client::fetch()` API.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Response panel rendering via terminal (temporary) | Zed's experimental View API for custom HTML/UI is not yet stable; the terminal fallback provides immediate response visibility while a richer panel is developed | Skipping response display entirely would leave users without feedback; the terminal path is a stepping stone, not the final design |
| OpenAPI spec validation not enforced in Phase 3 | Focuses on native execution and response viewing; spec validation remains a future feature | Adding OpenAPI validation now would expand scope significantly; the engine's design is spec-validation-ready (point to intercept) |
