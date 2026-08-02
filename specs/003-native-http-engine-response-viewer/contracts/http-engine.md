# Contract: Native HTTP Engine

**Feature**: `003-native-http-engine-response-viewer`

The internal contract between the request parser, the native HTTP engine, and the response panel. The engine is backed by `zed_extension_api::http_client::fetch()` (no `reqwest`/`tokio` — see [`research.md`](../research.md)).

## Entry Point

```rust
// src/http/executor.rs
pub async fn execute(request: &HttpRequest, opts: &EngineOptions) -> Result<HttpResponse, ExecutionError>
```

> Note: although the function signature is `async`, no async runtime is required. `zed_extension_api::http_client::fetch()` is synchronous from the extension's perspective (host-mediated I/O). The `async` marker documents intent and reserves the ability to wrap host callouts; the implementation calls `fetch()` directly and blocks the extension callback briefly.

## EngineOptions

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `timeout_ms` | `u64` | `30_000` | Request timeout (FR-011). |
| `redirect_policy` | redirect policy enum | `FollowLimit(5)` | Host redirect handling. |
| `decompress` | `bool` | `true` | Whether to rely on host auto-decompression (gzip/deflate/brotli) (FR-013). |

Populated from `config::EngineConfig` (below).

## Mapping Rules

### Request (`HttpRequest` → zed `http_client::HttpRequest`)

- `method`: mapped 1:1 for the 7 supported methods. `Custom` → `Err(ExecutionError::UnsupportedMethod)`.
- `url`: must be `http(s)://` (via `HttpRequest::is_valid_url()`); else `Err(ExecutionError::InvalidUrl)`.
- `headers`: copied key/value into the builder.
- `body`: `Some(String)` → `Some(body.as_bytes().to_vec())`; `None` → `None`.
- Validation: POST/PUT/PATCH require a body (`has_required_body()`).

### Response (zed `http_client::HttpResponse` → `HttpResponse`)

- `status_code`: copied; validated `100..=599`, else `InvalidResponseFormat`.
- `status_text`: derived from status code or host-provided reason.
- `headers`: collected into `HashMap` (last-wins on duplicates).
- `body`: `Vec<u8>` → UTF-8-lossy `String`; classified into `HttpResponseBodyKind`. If `body_kind == Binary`, store placeholder text and keep byte length.
- `execution_time_ms`: measured by the engine around the `fetch()` call.
- `body_kind` / `truncated`: set by the render-prepare step.

## Error Mapping (`ExecutionError`)

| Native condition | Error variant | User message |
|------------------|---------------|--------------|
| Malformed URL | `InvalidUrl(String)` | "Invalid URL: {url}. URLs must start with http:// or https://" |
| Unsupported method | `UnsupportedMethod(String)` | "Unsupported method for native execution" |
| DNS failure | `NetworkError("DNS")` | "Could not resolve host" |
| Connection refused | `NetworkError("refused")` | "Connection refused" |
| Timeout (> `timeout_ms`) | `TimeoutError(u64)` | "Request timed out after {ms}ms" |
| TLS/SSL error | `NetworkError("TLS")` | "TLS/SSL error: actionable detail" |
| Non-2xx (still delivered) | n/a (Completed) | handled by status rendering, not error |
| Generic host error | `NetworkError(String)` | sanitized, no raw error leakage |

## Out of Bounds

- Does **not** mutate the source `HttpRequest`.
- Does **not** persist anything to disk (saving is a panel/command concern).
- Does **not** enforce OpenAPI validation (future feature; interception point documented in [`plan.md`](../plan.md)).
