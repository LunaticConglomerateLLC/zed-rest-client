# Data Model: Native HTTP Execution Engine & Integrated Response Viewer

**Feature**: `003-native-http-engine-response-viewer`
**Phase**: 1 (design)
**Date**: 2026-08-01

> This document defines the entity types, fields, relationships, validation rules, and state transitions for the feature. Existing entities from Features 001/002 (`HttpRequest`, `HttpResponse`, `RequestExecution`, `ExecutionStatus`, `ExecutionError`, `TerminalOutput`) are carried forward and extended where noted.

## Entities

### 1. HttpRequest (carried from Feature 001/002 — `src/request_parser.rs`)

Extracted from a `.http`/`.rest` file block. Consumed unchanged by the native engine.

| Field | Type | Notes |
|-------|------|-------|
| `method` | `HttpMethod` enum | GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS (plus `Custom(String)` variant, which maps to an unsupported-native error if used) |
| `url` | `String` | Full URL or path; validated against `http(s)://` prefix |
| `http_version` | `String` | Default `"HTTP/1.1"` |
| `headers` | `HashMap<String, String>` | Passed through to the request |
| `body` | `Option<String>` | Optional body; required for POST/PUT/PATCH |
| `line_range` | `(usize, usize)` | Source location for cursor mapping |
| `name` | `Option<String>` | Optional `@name` annotation |
| `variables` | `HashMap<String, String>` | Resolved before dispatch |
| `file_number` | `usize` | Stable request index |

**Validation**:
- `is_valid_url()`: must start with `http://` or `https://`.
- `has_required_body()`: POST/PUT/PATCH must have a body.

### 2. NativeHttpRequest (NEW — `src/http/client.rs`)

The value handed to `zed_extension_api::http_client::fetch()`. Field-level mirror of `HttpRequest` mapped into the API's request builder.

| Field | Type | Notes |
|-------|------|-------|
| `method` | `zed::http_client::HttpMethod` | Mapped 1:1 from `HttpMethod` (GET/HEAD/POST/PUT/DELETE/OPTIONS/PATCH) |
| `url` | `String` | Lowercased scheme validated to `http(s)://` |
| `headers` | `Vec<(String, String)>` | Converted from `HashMap` for the builder |
| `body` | `Option<Vec<u8>>` | UTF-8 body bytes, or `None` |
| `redirect_policy` | enum `NoFollow` / `FollowLimit(u32)` / `FollowAll` | Default `FollowLimit(5)` |

**Relationship**: Produced from `HttpRequest` via a `try_from(HttpRequest) -> Result<Self, ExecutionError>` conversion. Fails on unsupported `Custom` method or invalid URL.

### 3. HttpResponseBodyKind (NEW — `src/panel/renderer.rs`)

Derived classification of the response body for rendering.

| Variant | Trigger |
|---------|---------|
| `Json` | Content-Type `application/json`, `*+json` |
| `Xml` | Content-Type `application/xml`, `text/xml`, `*+xml` |
| `Html` | Content-Type `text/html`, `application/xhtml+xml` |
| `Text` | `text/*` or unrecognized/missing Content-Type |
| `Binary` | Any other Content-Type (image, pdf, octet-stream, etc.) |

Also captured: `truncated: bool` flag when the body exceeds the display size cap.

### 4. PanelRenderOptions (NEW — `src/panel/renderer.rs`)

Controls how a response is laid out for terminal-panel output.

| Field | Type | Notes |
|-------|------|-------|
| `show_headers` | `bool` | Default true |
| `show_timing` | `bool` | Default true |
| `syntax_highlight` | `bool` | Default true; use ANSI tokens |
| `max_body_bytes` | `usize` | Display cap (default aligned to spec's ~10MB concern; truncated bodies flagged) |

### 5. HttpResponse (extended — `src/response_formatter.rs`)

| Field | Type | Notes |
|-------|------|-------|
| `status_code` | `u16` | From native response |
| `status_text` | `String` | Reason phrase or derived label |
| `headers` | `HashMap<String, String>` | From native response |
| `body` | `String` | Decoded, UTF-8-lossy body (or placeholder for binary) |
| `execution_time_ms` | `u64` | Measured wall-clock duration |
| `request_id` | `String` | Stable id for correlation |
| `body_kind` | `HttpResponseBodyKind` | **NEW** — derived at construction |
| `truncated` | `bool` | **NEW** — true if body was capped |

### 6. ResponsePanelSession (NEW — `src/panel/session.rs`)

One viewing session bound to the active `.http` file.

| Field | Type | Notes |
|-------|------|-------|
| `request` | `Option<HttpRequest>` | Most recent dispatched request |
| `response` | `Option<HttpResponse>` | Most recent completed response |
| `last_error` | `Option<ExecutionError>` | Most recent execution error |
| `status` | `ExecutionStatus` | Derived lifecycle (see states) |
| `is_in_flight` | `bool` | True while a request is being dispatched |
| `last_cancelled` | `bool` | Mirrors cancel acknowledgement |

**Relationships**:
- A session is created per active `.http` file and replaced on file focus change or explicit reset.
- `ResponsePanelSession` holds at most one `request` + one `response` at a time (`latest` wins); starting a new request does not corrupt a prior completed display — it simply supersedes it after completion.

## State Transitions

### ExecutionStatus (carried from Feature 001/002)

```
Pending ──► InProgress ──► Completed
                │          └──► Failed
                └─────────► Cancelled
```

- `Pending`: session created, nothing sent.
- `InProgress`: `fetch()` dispatched; user may Cancel (P2).
- `Completed`: native response received and rendered to the panel.
- `Failed`: native error mapped to a user-friendly `ExecutionError` and rendered.
- `Cancelled`: user cancelled an in-flight request; panel shows "Request cancelled".

## Validation Rules (from spec + research)

- **URL**: Must be `http(s)://`. Malformed → `ExecutionError::InvalidUrl`, user-friendly message, no crash.
- **Method**: Unsupported `Custom` → user-friendly error; native path supports the 7 spec methods only.
- **Large bodies**: Bodies exceeding `max_body_bytes` are truncated with `truncated = true` and a warning; never loaded fully into a render buffer beyond the cap.
- **Missing/unrecognized Content-Type**: rendered as `Text` (plain), never errors.
- **Binary Content-Type**: rendered as `Binary` → hex-dump or "Binary content (X bytes) — save to view" placeholder; never decoded to lossy text.
- **Timeout**: configurable, default 30s; timeout surfaces a user-friendly message.
- **Concurrency**: each request independent; new request supersedes prior display only on completion.

## Color-Coding (FR-004) — immutable mapping

| Status class | Color |
|--------------|-------|
| 2xx | green |
| 3xx | yellow |
| 4xx | red |
| 5xx | red |
| 1xx/unknown | neutral/default |
