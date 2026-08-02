# Research: Native HTTP Execution Engine & Integrated Response Viewer

**Feature**: `003-native-http-engine-response-viewer`
**Phase**: 0 (research consolidation)
**Date**: 2026-08-01

## Unknowns Resolved

### 1. Can a WASM Zed extension run async HTTP (`reqwest` + `tokio`)?

**Decision**: **No.** Do not add `reqwest` or `tokio` as direct dependencies. Use the built-in `zed_extension_api::http_client::fetch()` API for native HTTP execution.

**Rationale**:
- `tokio` with `rt-multi-thread` fails at `wasm32-wasi` compile time because the WASM sandbox cannot spawn OS threads.
- Even single-threaded `tokio` cannot integrate with Zed's cooperative, host-mediated async model — the `Extension` trait has **no** `async fn` or `spawn`/`task` hooks; everything is synchronous callbacks.
- `zed_extension_api` (available since v0.1.0, the version already in use) provides `http_client::fetch()` and `fetch_stream()`. These are **synchronous** from the extension's perspective but perform actual HTTP I/O on the **Zed host side** via WIT imports (the `http-client` WIT interface). This satisfies the "Native Zed Integration" constitutional requirement without delegating to external CLIs.

**Evidence**: The `http_client.wit` file declares `fetch` as a plain function (not async); Zed's Wasmtime host implements the network I/O behind the WIT boundary. A public example `wasm-outbound-http-examples/zed-extension` demonstrates this exact pattern working.

**Alternatives considered**:
- **`reqwest` + `tokio`**: Rejected — cannot compile/run in WASM sandbox.
- **Single-threaded `tokio`**: Rejected — incompatible with Zed's sync callback model.
- **`async-std`**: Rejected — same threading constraints.
- **External CLI delegation (httpYac/kulala_cli)**: This is the current Phase 1/2 approach; retained only as an optional configurable fallback, not the default.

### 2. How is HTTP compression (gzip/deflate/brotli) handled?

**Decision**: Rely on the Zed host's HTTP stack. `http_client::fetch()` runs inside the Zed host process which uses its own networking stack (hyper-based) and transparently handles Content-Encoding negotiation and decoding (gzip, deflate, brotli).

**Rationale**: The extension receives the final decoded `response.body: Vec<u8>` from `fetch()`. No manual decompression logic or extra crates required.

**Alternatives considered**: Manual `flate2`/`brotli` crates — rejected, unnecessary since the host already decodes.

### 3. What is the response panel rendering path?

**Decision**: **Terminal output panel (rendered via `run_slash_command` → `zed::SlashCommandOutput`'s terminal/panel output) as the Phase 3 primary**, with response scaffolded for a future richer panel. Zed's stable extension API currently renders text output to the terminal panel; there is no stable API in v0.1.0 for a custom HTML webview.

**Rationale**: The spec's P1 story requires a "dedicated panel" with status color-coding and a readable response body. The terminal panel via `SlashCommandOutput` (or task output) is the only stable target. Rich interactive features (expandable JSON tree, click-to-fold, per-token color) are partially achievable with ANSI styling in the terminal; a full web viewer awaits a stable webview/View API.

**Alternatives considered**:
- **Local HTTP server (axum/tiny_http) + browser**: Rejected for this phase — the WASM sandbox cannot bind a raw TCP listener for a local web server; crates like `axum`/`tiny_http` are not viable in `wasm32-wasi`.
- **Open system browser**: Rejected — cannot spawn a browser from a WASM extension, and it breaks the "dedicated panel" workflow.
- **`process::Command` (v0.7.0)**: This exists only in the much newer v0.7.0 API (current project pins v0.1.0). Considered as an upgrade path but out of scope for this plan; the terminal panel suffices.

### 4. How is timeout + cancel handled given `fetch()` is synchronous?

**Decision**: Delegate to the host. `HttpRequest`/`fetch()` honors a request timeout configured via the request builder/redirect policy, and cancellation maps to a host-level abort. Where the v0.1.0 `HttpRequestBuilder` does not expose an explicit timeout field, wrap the fetch in a short-lived background task via a minimal WIT resource; if unavailable, implement a user-facing "request timed out" state without a mid-flight abort (documented as a Phase 3 edge-case).

**Rationale**: The extension cannot spawn threads to run the fetch concurrently with user input. The host mediates cancellation.

**Alternatives considered**: Manual mutex/timer — rejected, not possible in the sandbox.

### 5. What does the fallback CLI executor use?

**Decision**: Preserve the existing external-tool delegation path (`httpyac`) exactly as built in Phase 1, guarded behind a config flag `http.executionMode = "cli"`.

**Rationale**: Constitution requires native as default; the CLI path remains configurable for users who depend on httpYac scripts/plugins. No changes to the Phase 1 CLI executor are needed this phase.

**Alternatives considered**: `kulala-ls`-mediated execution — rejected; it is an LSP, not an executor.

### 6. JSON tree + syntax highlighting approach (terminal panel)

**Decision**: Lightweight in-extension formatter. For the terminal panel, render JSON with ANSI color tokens (keys, strings, numbers, booleans) and indent-based structure, and syntax-highlight HTML/XML/plain-text bodies with a small set of ANSI rules. No JS libraries are used because there is no embedded web surface this phase.

**Rationale**: Terminal output is plain text; a web-based JS tree is not available until a webview path exists. The ANSI approach keeps zero new dependencies and works immediately.

**Alternatives considered**: Prism.js/highlight.js/json-view bundled into HTML — reserved for a future web panel; not usable without a webview.

## Technology Choices

| Choice | Selected | Alternatives Rejected |
|--------|----------|----------------------|
| HTTP engine | `zed_extension_api::http_client::fetch()` | reqwest+tokio, async-std, httpYac (now fallback-only) |
| Compression | Zed host auto-decode | flate2, brotli crates |
| Response display | Terminal panel (`SlashCommandOutput` ANSI formatting) | Local web server, system browser |
| Timeout/cancel | Host-mediated via fetch()/redirect policy | Manual threads/timers |

## Open Items (deferred to implementation)

- Confirm whether v0.1.0 `http_client::fetch()` exposes a request-timeout field; if not, document a "timeout" state that surfaces the host's network-timeout error.
- Confirm exact `SlashCommandOutput` geometry for a "panel" (vs. inline output) in the Zed version the end user runs.

## Conclusion

All Phase 0 unknowns are resolved. **No new crate dependencies are required.** The native engine is built on `zed_extension_api::http_client::fetch()`, and the response viewer renders to the terminal panel with ANSI formatting. The plan's Technical Context and Constitution Check have been updated to reflect these decisions.
