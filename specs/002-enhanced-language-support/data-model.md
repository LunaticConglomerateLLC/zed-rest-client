# Data Model: Enhanced Language Support & Multi-Request Management

**Feature**: Enhanced Language Support & Multi-Request Management
**Date**: 2026-07-31
**Phase**: Phase 1 - Design & Contracts

## Core Entities (New & Modified)

### 1. HttpRequest (Modified)

Represents a parsed HTTP request block from a `.http` or `.rest` file. Extended from Phase 1 with a stable identifier.

**Fields** (new/changed fields marked with `[+]`):
- `method: HttpMethod` — HTTP method
- `url: String` — Complete request URL
- `http_version: String` — HTTP version (default: "HTTP/1.1")
- `headers: HashMap<String, String>` — Request headers
- `body: Option<String>` — Request body content
- `line_range: (usize, usize)` — Start and end line numbers in source file
- `name: Option<String>` — Optional request name from `@name` annotation
- `variables: HashMap<String, String>` — Variables defined in the block
- **[+]** `file_number: usize` — Stable index assigned after parsing (0-based, assigned by `parse_file()`). Survives re-parses of the same block at different line positions.

**Validation Rules**:
- `method` must be a valid HTTP method
- `url` must be non-empty (but may not be a valid URL — e.g., `{{baseUrl}}/users`)
- `line_range` must satisfy `start <= end`
- `file_number` is assigned by `parse_file()` and must be unique within a `FileContext`

**State Transitions**: N/A (immutable after parsing; re-parsing creates new instances)

---

### 2. FileContext (Modified)

Represents the context of the file being edited. Extended from Phase 1 with file-level parsing.

**Fields** (new/changed marked with `[+]`):
- `path: String` — Absolute path to the file
- `content: String` — Complete file content
- `language: String` — File language/extension
- `requests: Vec<HttpRequest>` — Sorted by `file_number`
- **[+]** `separator_indexes: HashMap<usize, usize>` — Maps separator line numbers to `file_number` of the request they precede

**New Method**:
- `parse_file()` — Splits content at `###` delimiters, parses each block via `parse_request_block()`, skips malformed blocks (logs warning), assigns sequential `file_number` values. Returns `Vec<HttpRequest>`.

**Modified Methods**:
- `new()` — Now calls `parse_file()` internally instead of accepting pre-parsed requests. Signature changes to `new(path, content, language)` without the `requests` parameter.

**Validation Rules**:
- Requests are sorted by `file_number` (stable ordering, not line position)
- `separator_indexes` entries correspond to actual `###` lines in content

---

### 3. CompletionItem (New)

Represents a suggestion entry for autocompletion. Used internally by the extension for potential future built-in completions; currently served by `kulala-ls` LSP.

**Fields**:
- `label: String` — Display text (e.g., "GET", "Content-Type")
- `kind: CompletionKind` — Category of the suggestion
- `detail: Option<String>` — Description or example (e.g., "HTTP GET method", "application/json; charset=utf-8")

**Validation Rules**:
- `label` must be non-empty
- `kind` must be a valid `CompletionKind` variant

---

### 4. CompletionKind (New)

Enumeration of completion suggestion categories.

**Variants**:
- `Method` — HTTP method (GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD)
- `Header` — HTTP header name (Content-Type, Authorization, Accept, etc.)
- `MimeType` — MIME type (application/json, text/plain, etc.)
- `Scheme` — URL scheme (http://, https://)
- `HttpVersion` — HTTP version (HTTP/1.1, HTTP/2)

**Validation Rules**: N/A (enumeration is immutable)

---

## Unchanged Entities (Carried from Phase 1)

The following entities from Phase 1 are unchanged in Phase 2:

- **HttpResponse** — Response data from executed requests
- **HttpMethod** — Enumeration of HTTP methods
- **RequestParseError** — Parsing error variants
- **ExecutionError** — Execution error variants
- **RequestExecution** — Execution context and state
- **ExecutionStatus** — Execution state machine
- **CursorPosition** — Editor cursor position
- **TerminalOutput** — Formatted terminal output
- **OutputType** — Output category enum

---

## Entity Relationships

### Primary Relationships

```
FileContext (1) ────── (*) HttpRequest          (file_number ordering)
HttpRequest (1) ──────── (1) RequestExecution
RequestExecution (1) ──── (?) HttpResponse
RequestExecution (1) ──── (?) ExecutionError
HttpRequest (*) ──────── (?) HttpMethod
CompletionItem (*) ────── (1) CompletionKind
```

### Key Relationships Explained

1. **FileContext → HttpRequest**: One file contains multiple requests, now ordered by stable `file_number`
2. **HttpRequest → RequestExecution**: One request can have multiple executions (history)
3. **RequestExecution → HttpResponse/ExecutionError**: Mutually exclusive success/error states
4. **CompletionItem → CompletionKind**: Each suggestion has one category for contextual filtering

---

## Data Flow

### File Parsing Flow (Enhanced)

```
File Content → split at "###" → collect blocks
  → for each block: parse_request_block()
    → HttpMethod::from_str() → validate
    → parse headers (name: value)
    → parse body (after blank line)
  → assign file_number sequentially
  → collect into Vec<HttpRequest>
  → populate separator_indexes
  → sort by file_number
```

### Cursor-Aware Execution Flow (Unchanged)

```
Cursor Position → find_request_at_cursor(file_number)
  → if found: extract request → execute
  → if not found: find_nearest_request() → execute
  → if no requests: show "No requests found"
```

### Completion Flow (New)

```
User types in .http file
  → Zed triggers completion (cursor-dependent)
  → LSP (kulala-ls) receives document + cursor
  → LSP returns CompletionItem[] based on context
  → Zed displays filtered suggestions
  → User selects → text inserted
```

### Formatting Flow (New)

```
User triggers format (manual or on-save)
  → Zed pipes buffer content to external command
  → kulala-fmt-stdin wrapper: stdin → temp file → kulala-fmt format → stdout
  → Zed reads stdout, diffs against original
  → Buffer updated, cursor preserved
```

---

## Performance Considerations

### Parsing
- **Incremental parsing**: Re-parse file on buffer change; cache unchanged blocks
- **File_number stability**: Assigned by position in file, not line number — survives insertions/deletions before a block
- **Large files**: Target <100ms for 500-line files with 50 request blocks

### Completion
- **LSP performance**: Delegated to `kulala-ls`; Zed caches results
- **Initial LSP startup**: ~1-2 second cold start for Node.js LSP; subsequent completions are near-instant

### Formatting
- **External process**: ~50-100ms for typical `.http` files invoked via shell command
- **No blocking**: Runs asynchronously; editor remains responsive

---

## Security Considerations

### Input Safety
- **Grammar WASM**: `tree-sitter-http` runs in Zed's WASM sandbox; cannot access filesystem or network
- **LSP process**: `kulala-ls` is an external process with stdio communication only; no file system access beyond what Zed provides
- **Formatter wrapper**: Wrapper script creates temp files with `mktemp`; cleaned up after use

### Tool Availability
- **Graceful degradation**: If `kulala-ls` is not installed, no completion is provided (Zed falls back to word completion). No crash.
- **Formatter missing**: If `kulala-fmt` wrapper is not configured, formatting command shows an error message. No buffer modification.
- **Grammar missing**: If grammar fails to compile (broken WASM), Zed falls back to plain text editing. No crash.

---

## Extension Points

### Phase 3 Extensions (Future)
- **Variable substitution**: Resolve `{{variables}}` and `@name = value` in request URLs
- **Environment support**: `.env` files and environment-specific configurations
- **OpenAPI integration**: Hover documentation, generate request from spec
- **Response validation**: Assert expected status codes and response bodies
- **Request history**: Persist and replay previous executions

---

## Summary

This data model extends Phase 1's foundation with:

- **2 new entities**: `CompletionItem`, `CompletionKind` for completion data
- **2 modified entities**: `HttpRequest` (adds `file_number`), `FileContext` (adds `parse_file()`, `separator_indexes`)
- **7 unchanged entities**: Carried from Phase 1 without modification
- **4 unchanged support types**: `CursorPosition`, `TerminalOutput`, `OutputType` from Phase 1

The model balances Phase 2 needs (multi-request parsing, completion types) while maintaining backward compatibility with Phase 1's execution pipeline and leaving clear extension points for future features.
