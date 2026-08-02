# Quickstart: Native HTTP Engine & Response Viewer

**Feature**: `003-native-http-engine-response-viewer`

A validation guide proving the feature works end-to-end. It references the detailed definitions in [`data-model.md`](./data-model.md) and the contracts in [`contracts/`](./contracts/) rather than duplicating them.

## Prerequisites

- Zed with the `zed-rest-client` extension loaded.
- A reachable `.http`/`.rest` test endpoint (e.g., a public API or `httpbin.org`).
- No external CLI tools required for native mode (that is the point of this feature).
- Optional test deps for the Rust test-suite path: `cargo`, a local target for unit tests.

## Build & Load

```bash
# Compile the extension to WASM and confirm it builds
wasm32-wasip1/wasi  # or the toolchain target your Zed uses
cargo build --target wasm32-wasip1 --release

# Load the extension in Zed, then run the dependency check slash command
# from a .http file:
/check-tools
```

Expected: `httpyac: NOT FOUND` and `kulala-ls: NOT FOUND` do **not** prevent execution (native mode is the default).

## Test Suite (validation before manual run)

```bash
cargo test --lib           # unit tests (parser, engine mapping, renderer, config)
cargo test --tests         # integration + contract tests
cargo test -- --nocapture  # shows detailed output
```

Expected: all tests pass, including engine coverage above the constitution's 90% threshold (SC-006). Write/adjust a failing test first per the TDD mandate before changing engine code.

## Manual Scenarios

### 1. Native GET (US1, SC-001)

1. Create `cases.http`:
   ```
   ### Ping
   GET https://httpbin.org/get HTTP/1.1
   ```
2. Place the cursor in the block and send the request (keybinding `Ctrl+Shift+R` or CodeLens click).
3. **Expected**: a response panel appears showing a 2xx status (color-coded green), response time in ms, headers as key/value rows, and a JSON body (US2, FR-003, FR-004).

### 2. Native POST with JSON body (US1)

```
### Create
POST https://httpbin.org/post HTTP/1.1
Content-Type: application/json

{"name":"test","count":3}
```
- Send → **Expected**: echo back with the `POST` method and the JSON body; body rendered as structured/annotated JSON (FR-007).

### 3. No CLI tools present (US1, SC-007)

Ensure `httpyac`/`kulala_cli` are not on PATH. Repeat scenario 1. **Expected**: still executes natively without error.

### 4. Unreachable host → friendly error (US1, SC-003)

```
### Bad
GET https://nonexistent-domain-xyz.invalid HTTP/1.1
```
- **Expected**: a clear message like "Could not resolve host" (DNS) within ~5s — no raw error dump (FR-010). See [`contracts/http-engine.md`](./contracts/http-engine.md) for the full error mapping.

### 5. Timeout (FR-011)

Set `http.timeoutMs` low (e.g., `2000`) and send to a slow/unreachable endpoint. **Expected**: "Request timed out after 2000ms".

### 6. Binary body (spec edge case)

Send to an endpoint returning `image/png` or `application/pdf`. **Expected**: `"Binary content (N bytes) — save to view"` placeholder, not lossy text.

### 7. Large body truncation

Request a body larger than `http.maxBodyBytes`. **Expected**: warning + `"… (truncated to N bytes)"` suffix; no memory exhaustion.

### 8. Invalid URL (spec edge case)

```
### Malformed
GET httpx://bad HTTP/1.1
```
- **Expected**: "Invalid URL…" user-friendly message, no crash.

### 9. Config fallback to CLI (FR-002)

In Zed settings set `"http.executionMode": "cli"`. Repeat scenario 1. **Expected**: request still completes via the httpYac path when installed; a clear notice when the CLI is unavailable.

### 10. Cancel in-flight (US4, SC-002)

Send to a slow endpoint; trigger Cancel (`Ctrl+Shift+C`). **Expected**: "Request cancelled" within 1s; graceful no-op if nothing is in flight.

### 11. Re-run last request (US5)

Send scenario 1, move cursor to a different block, then Re-run (`Ctrl+Shift+Enter`). **Expected**: the original request is re-sent, not the one under the cursor.

### 12. Save response (US6)

After a response, trigger Save (`Ctrl+Shift+S`). **Expected**: a file is written with the body and a Content-Type-derived extension (`.json`/`.xml`/`.html`/`.txt`), default filename including the response timestamp.

## Definition of Done

- [ ] Scenarios 1, 2, 3, 4, 6, 7, 8 pass (P1 core + guards).
- [ ] Scenarios 9, 10 pass (P2).
- [ ] Scenarios 11, 12 pass (P3).
- [ ] `cargo test` green with engine coverage ≥90% (SC-006).
- [ ] No external CLI required for the default native path (SC-007).
