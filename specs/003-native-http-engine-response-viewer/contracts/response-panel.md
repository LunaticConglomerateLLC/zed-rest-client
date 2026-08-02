# Contract: Response Panel Renderer

**Feature**: `003-native-http-engine-response-viewer`

The contract for turning a completed `HttpResponse` into the panel display. Phase 3 renders to the terminal panel (`zed::SlashCommandOutput`/task output) with ANSI styling — see [`research.md`](../research.md) "Response Panel Rendering" for the wide-webview rationale.

## Entry Point

```rust
// src/panel/renderer.rs
pub fn render(response: &HttpResponse, opts: &PanelRenderOptions) -> String
```

Returns a string ready for panel output.

## Rendering Rules

### Status line (FR-003, FR-004)

```
HTTP {status_code} {status_text} · {execution_time_ms}ms
```

Color-coded per immutable mapping:

| Class | Color |
|-------|-------|
| 2xx | green |
| 3xx | yellow |
| 4xx / 5xx | red |
| other | neutral |

### Headers (FR-003)

```
{Header-Name}: {value}
```
One line per header, emitted only when `show_headers` is true.

### Body (FR-007)

Dispatched by `HttpResponseBodyKind`:

- `Json` → annotated JSON with ANSI tokens; indentation preserved for tree-like readability. (Interactive expand/collapse is a future webview feature; Phase 3 renders structured JSON.)
- `Xml` → ANSI-tagged XML syntax highlighting.
- `Html` → ANSI-tagged HTML syntax highlighting.
- `Text` → verbatim plain text, no highlighting.
- `Binary` → `"Binary content ({bytes} bytes) — save to view"` placeholder, never decoded.

### Guards

- `truncated == true` → suffix `"… (truncated to {max_body_bytes} bytes)"` plus a warning line.
- Body bytes are never fully materialized into the render buffer beyond `max_body_bytes` (see [`data-model.md`](../data-model.md) validation rules).
- Rendered output is captured once per request; re-render is idempotent given the same `HttpResponse`.

## Out of Bounds

- Does **not** send requests or mutate `HttpResponse`.
- Does **not** write files (saving is the "Save Response" command's concern, FR-009).
- Does **not** depend on a web server or JS library in Phase 3 (see [`research.md`](../research.md)).
