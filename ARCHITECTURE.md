# Architecture

High-level design of the zed-rest-client Zed extension.

## System Overview

```
User opens .http file in Zed
         │
         ▼
┌─────────────────────────────────┐
│  Zed Extension Host (WASI/Wasmer)│
│                                  │
│  ┌────────────────────────────┐ │
│  │  ZedRestClientExtension    │ │
│  │  ├─ language_server_command│ │ ── kulala-ls (LSP)
│  │  ├─ send_request_command   │ │ ── httpyac (executor)
│  │  └─ check_tools_command    │ │ ── CLI discovery
│  └────────────────────────────┘ │
│                                  │
│  ┌────────────────────────────┐ │
│  │  request_parser            │ │
│  │  ├─ HttpRequest            │ │
│  │  ├─ FileContext            │ │
│  │  ├─ parse_file()           │ │
│  │  └─ cursor-aware lookup    │ │
│  └────────────────────────────┘ │
│                                  │
│  ┌────────────────────────────┐ │
│  │  executor                  │ │
│  │  └─ RequestExecution       │ │
│  │     (delegates to httpyac) │ │
│  └────────────────────────────┘ │
└─────────────────────────────────┘
         │
         ▼
┌─────────────┐  ┌──────────┐  ┌───────────┐
│  httpyac    │  │kulala-ls │  │kulala-fmt │
│  (HTTP CLI) │  │ (LSP)    │  │(formatter)│
└─────────────┘  └──────────┘  └───────────┘
```

## Module Responsibilities

### `src/request_parser.rs` — HTTP File Parsing

**Purpose**: Parse `.http`/`.rest` file content into structured request objects and provide cursor-aware lookups.

**Key types**:
- `HttpMethod` — enum of supported HTTP methods (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS)
- `HttpRequest` — parsed request with method, URL, headers, body, line range, file_number, name, variables
- `HttpRequestBuilder` — builder pattern for constructing `HttpRequest`
- `FileContext` — parsed file with requests, separator indexes, cursor-based lookup methods
- `CursorPosition` — line/column pair for editor cursor

**Key functions**:
- `FileContext::parse_file(content)` — split at `###`, parse each block, assign file_numbers
- `FileContext::find_request_at_cursor(cursor)` — exact match by line range
- `FileContext::find_nearest_request(cursor)` — Manhattan distance fallback
- `FileContext::find_request_by_number(n)` — O(1) lookup by stable index
- `FileContext::find_separators(content)` — locate all `###` lines
- `FileContext::parse_request_block(lines, start)` — parse multi-line request block
- `FileContext::parse_request_from_line(line, num)` — parse single request line

### `src/executor.rs` — Request Execution

**Purpose**: Execute parsed HTTP requests by delegating to the `httpyac` CLI tool.

**Key types**:
- `RequestExecution` — tracks request, response, error, status (Pending/InProgress/Completed/Failed/Cancelled), and timing
- `ExecutionStatus` — linear state enum (Pending → InProgress → Completed | Failed | Cancelled)

**Current state**: Placeholder — returns `ToolNotInstalled` error. Full `httpyac` integration ships in a future phase.

### `src/error_handler.rs` — Error Types

**Purpose**: Define typed errors for parsing and execution failures.

**Key types**:
- `RequestParseError` — InvalidMethod, InvalidUrl, InvalidHeader, MissingBody, InvalidSyntax, CursorNotOnRequest
- `ExecutionError` — ToolNotInstalled, ToolExecutionFailed, NetworkError, TimeoutError, InvalidResponseFormat, AuthorizationError

### `src/response_formatter.rs` — Output Formatting

**Purpose**: Structure HTTP responses and terminal output for display.

**Key types**:
- `HttpResponse` — status code, status text, headers, body, timing, request ID
- `OutputType` — Success, Error, Info, Warning
- `TerminalOutput` — content + type + timestamp for terminal display
- `ExecutionStatus` — linear state tracking for executions

### `src/lib.rs` — Extension Entry Point

**Purpose**: Register the extension with Zeds Extension API, wire commands and LSP.

**Key features**:
- `ZedRestClientExtension` implementing `zed_extension_api::Extension`
- `language_server_command()` — discovers `kulala-ls` via `worktree.which()`
- `register_extension!()` — macro entry point for WASM compilation

**Future additions**: `send_request_command`, `check_tools_command`.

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
FileContext::from_content(path, content, language)
    │
    ├─ parse_file(content) → Vec<HttpRequest>
    └─ separator_indexes populated
    │
    ▼
FileContext::find_request_at_cursor(cursor)
    │
    ├─ Found → extract request text
    └─ Not found → fallback: find_nearest_request(cursor)
         │
         ├─ Found → extract request text
         └─ Not found → display "No requests found"
    │
    ▼
executor::execute(request)
    │
    ▼
httpyac send → stdout
    │
    ▼
TerminalOutput → display in terminal panel
```

## Design Decisions

1. **No binary bundling** — Tools must be user-installed. Extensions in Zeds Wasm sandbox cannot bundle or download native binaries. The `Extension` trait provides `worktree.which()` for PATH discovery.

2. **TDD mandate** — All `.rs` file changes require RED (failing test) before GREEN (implementation). Non-Rust artifacts (.scm, .toml, .sh, .md) are exempt.

3. **External tool delegation** (constitution violation, justified) — HTTP execution delegates to `httpyac`. This is necessary because implementing an HTTP client from scratch inside a Wasm sandbox is impractical given the constraints.

4. **Formatter wrapper** (constitution violation, justified) — Formatting uses a bash wrapper script (`kulala-fmt-stdin`). This is necessary because the extension cannot spawn processes and `kulala-fmt` does not support stdin/stdout.

5. **No format_provider API** — Zed extensions have no programmatic formatter API. Formatting is a user configuration setting (in `settings.json`) using the external formatter model.

6. **No completion_provider API** — Zed extensions have no programmatic completion API. Completions are provided through an LSP server (`kulala-ls`).

7. **Grammars compile to WASM** — Tree-sitter grammars are compiled to WebAssembly by Zed at load time. The extension declares the grammar repository and pin in `extension.toml`.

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