# Research: Enhanced Language Support & Multi-Request Management

**Feature**: Enhanced Language Support & Multi-Request Management
**Date**: 2026-07-31
**Phase**: Phase 0 - Outline & Research

## Research Findings

### 1. Syntax Highlighting: Tree-sitter Grammar

**Decision**: Integrate the `rest-nvim/tree-sitter-http` grammar via `extension.toml` as a WASM-compiled Tree-sitter parser.

**Rationale**:
- **Maturity**: ~200 stars, actively maintained by the rest.nvim team, covers the full JetBrains HTTP Client format
- **Comprehensive node types**: 42 named node types including `method`, `target_url`, `header` (with `name`/`value` sub-nodes), `comment`, `json_body`, `xml_body`, `graphql_body`, `raw_body`, `request_separator` (`###`)
- **Embedded language support**: Grammar exposes body nodes by type (`json_body`, `xml_body`) enabling Zed's `injections.scm` to apply JSON/XML highlighting inside request bodies
- **Zed compatibility**: Zed loads Tree-sitter grammars as WASM binaries; `rest-nvim/tree-sitter-http` compiles cleanly to WASM and is already used by the `zed-http-grpc` extension

**Alternatives considered**:
- **TextMate grammars**: Not supported by Zed (tracked in zed-industries/zed#18320). Not viable.
- **Writing a custom grammar from scratch**: Unnecessary duplication of effort; `rest-nvim/tree-sitter-http` already covers all required token types
- **No grammar (regex-based highlighting)**: Would require reimplementing highlighting logic; fragile and limited

**Implementation**:
- Register in `extension.toml`: `[grammars.http]` with pinned commit SHA from `rest-nvim/tree-sitter-http`
- Rewrite `languages/http/highlights.scm` targeting the grammar's actual node names
- Add `languages/http/injections.scm` to embed JSON/XML highlighting in body nodes
- Convert `languages/http.toml` to `languages/http/config.toml` (Zed convention)

**Grammar node → capture mapping**:
| Node | Capture | Purpose |
|---|---|---|
| `(method)` | `@function.method` | HTTP method (GET, POST, etc.) |
| `(target_url)` | `@string.special.url` | Request URL |
| `(header (name) ...)` | `@property` | Header key |
| `(header (value) ...)` | `@string` | Header value |
| `(comment)` | `@comment` | Comments |
| `(json_body)` | `@string.special` | JSON body |
| `(request_separator)` | `@comment.documentation` | `###` delimiters |

---

### 2. Multi-Request Parsing: Line-Based State Machine

**Decision**: Extend the existing `FileContext` parser in `src/request_parser.rs` with a file-level `parse_file()` method that splits content at `###` delimiters and delegates to the existing `parse_request_block()` for each block. Add a `CompletionItem` type and associated data structures.

**Rationale**:
- **Builds on existing code**: `FileContext::find_separators()`, `parse_request_block()`, `find_request_at_cursor()`, and `find_nearest_request()` are already implemented and tested (14 unit tests pass)
- **Cursor-to-request mapping**: Already works via `line_range` overlay; Phase 2 just needs to ensure `parse_file()` feeds this data correctly
- **Phase 1 parser handles**: method, URL, headers, body, comments, line ranges — all the pieces needed for multi-request support
- **Complete file parsing was the original Phase 5 task** (T033); Phase 2 brings it forward

**Enhancements needed**:
- Add `file_number` field to `HttpRequest` for stable identification across parses
- Add `separator_indexes: HashMap<usize, usize>` to `FileContext` mapping separator lines to request indices
- Graceful error handling: malformed blocks produce `RequestParseError` warnings, not crashes
- Empty leading/trailing blocks are skipped

---

### 3. Cursor-Aware Request Execution

**Decision**: Already implemented in Phase 1 via `FileContext::find_request_at_cursor()` and `find_nearest_request()`. The "Send Request" command extracts the cursor position from Zed's editor API and uses these methods.

**Rationale**:
- **No new parsing logic needed**: The cursor-to-request mapping is a solved problem
- **Edge cases handled**: Cursor on separator lines, empty areas, single-request files — all have existing handling
- **What Phase 2 adds**: Wire this logic into Zed's command dispatch via the actual `zed_extension_api::Extension` trait implementation

**User Story 2.3 is primarily integration work** — connect the existing parsing engine to Zed's editor state.

---

### 4. Autocompletion: Language Server Approach

**Decision**: Integrate `kulala-ls` (`mistweaverco/kulala-ls`) as an external language server for `.http` files, declared in `extension.toml` and discovered via `worktree.which()` in Rust code.

**Rationale**:
- **Zed extension API limitation**: Extensions cannot implement `CompletionProvider` directly — only LSP servers can provide completions to Zed's completion UI
- **kulala-ls coverage**: Provides method completion, header name completion, header value completion (MIME types), scheme completion, and variable completion — exactly matches FR-004, FR-005, FR-006
- **Lightweight integration**: The extension only needs to declare the language server and find its binary; Zed handles all completion UI automatically
- **Active project**: 90+ stars, maintained alongside kulala ecosystem

**Implementation**:
- `extension.toml` declares `[language_servers.kulala-ls]` with `languages = ["HTTP"]`
- `src/lib.rs` implements `language_server_command()` using `worktree.which("kulala-ls")`
- Graceful error message if `kulala-ls` is not installed: "Install with: npm install -g @mistweaverco/kulala-ls"

**Alternatives considered**:
- **Simple completion language server**: A custom Mini-LSP would provide word completion but miss MIME types and context-awareness. More work for less capability.
- **Word-based completion (Zed built-in)**: Only completes words already in the buffer. Cannot suggest header names or MIME types the user hasn't typed before. Insufficient.
- **Bundling kulala-ls binary**: Against Zed extension policy; extensions cannot ship binaries. Auto-download (like Ruff extension) is possible but overengineered for Phase 2.

**Risk**: `kulala-ls` is a Node.js application — requires Node.js on the user's system. This is acceptable for Phase 2 as many developers already have Node.js installed.

---

### 5. File Formatting: External Formatter via Zed Settings

**Decision**: Document `kulala-fmt` (`mistweaverco/kulala-fmt`) as the recommended formatter with a stdin-wrapper script, configured in the user's `settings.json`. The extension does not programmatically control formatting — it's a Zed core feature.

**Rationale**:
- **No extension API for formatting**: Zed's `zed_extension_api` has no `format_provider` trait; extensions cannot implement formatting logic
- **Zed's external formatter**: Configured via `settings.json` under `languages.HTTP.formatter.external`; Zed pipes buffer to stdin, reads formatted output from stdout
- **kulala-fmt limitation**: `kulala-fmt` does not support stdin input — it operates on file paths only. A wrapper script is required
- **Alternative tools**: `httpYac` has no `--fmt` flag; `kulala-fmt` is the only viable formatter
- **Cursor preservation**: Zed handles this automatically via diff-based buffer updates (line-level + word-level diffs)

**Implementation**:
- Document in `USAGE.md`: how to install `kulala-fmt` (`npm install -g @mistweaverco/kulala-fmt` or `brew install kulala-fmt`)
- Provide a wrapper script `scripts/kulala-fmt-stdin` that reads stdin to temp file, runs `kulala-fmt format`, outputs to stdout
- Document in `USAGE.md`: how to configure Zed's `settings.json`:
  ```json
  {
    "languages": {
      "HTTP": {
        "formatter": {
          "external": {
            "command": "/path/to/kulala-fmt-stdin",
            "arguments": []
          }
        },
        "format_on_save": "on"
      }
    }
  }
  ```
- Extension provides a `check-tools` command that verifies `kulala-fmt` availability and suggests installation

**Alternatives considered**:
- **Custom Rust formatter**: Would require implementing HTTP file formatting from scratch. Out of scope for Phase 2; `kulala-fmt` is mature and maintained.
- **prettier plugin**: No Prettier plugin exists for `.http` files. Would require writing one.

---

### 6. Extension Registration Architecture

**Decision**: Replace the placeholder `ZedRestClientExtension` struct with a proper `impl zed::Extension` that:
1. Registers the "Send Request" command (for FR-003 via `register_command`)
2. Provides `language_server_command()` for `kulala-ls` (for FR-004/005/006)
3. Dispatches cursor-aware request extraction when the command is invoked

**Implementation**:
```rust
struct ZedRestClientExtension;

impl zed::Extension for ZedRestClientExtension {
    fn new() -> Self { Self }

    fn language_server_command(
        &mut self,
        _id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        // Find kulala-ls or return error
    }
}

zed::register_extension!(ZedRestClientExtension);
```

**The existing parser code** (`request_parser.rs`, `executor.rs`, `response_formatter.rs`, `error_handler.rs`) remains unchanged in Phase 2 — they are already feature-complete for single-request parsing and error handling.

---

### 7. Language Config Format Migration

**Decision**: Migrate `languages/http.toml` to `languages/http/config.toml` (Zed convention), and add the `grammar = "http"` field to wire up the Tree-sitter grammar.

**Rationale**: Zed's official extension structure places language config in `languages/<lang>/config.toml` (not `languages/<lang>.toml`). The grammar field is required for syntax highlighting to activate.

---

## Architecture Decisions

### Components and Responsibilities

| Component | Responsibility | Changed in Phase 2? |
|---|---|---|
| `src/request_parser.rs` | Parse `.http` files, cursor mapping | Enhanced: add `parse_file()` |
| `src/executor.rs` | Delegate execution to httpYac | No change |
| `src/response_formatter.rs` | Format responses for display | No change |
| `src/error_handler.rs` | Error types and messages | No change |
| `src/lib.rs` | Extension registration + LSP | **Replaced**: real `impl Extension` |
| `languages/http/config.toml` | Language definition + grammar | **New**: migrated from http.toml |
| `languages/http/highlights.scm` | Syntax highlighting queries | **Rewritten**: for tree-sitter-http |
| `languages/http/injections.scm` | Embedded language injection | **New** |
| `extension.toml` | Extension manifest | **Enhanced**: grammar + LSP entries |
| `scripts/kulala-fmt-stdin` | Formatter wrapper script | **New** |

### Dependencies

- **kulala-ls** (npm): Language server for completions — optional, graceful fallback
- **kulala-fmt** (npm/brew): File formatter — optional, user-configured
- **rest-nvim/tree-sitter-http**: Tree-sitter grammar — bundled as WASM, always available
- **httpYac** (npm/cargo): HTTP request executor — required from Phase 1

---

## Unresolved Items

All research items resolved. No NEEDS CLARIFICATION markers remain.

---

**Research Status**: Phase 0 research complete. Ready for Phase 1 design artifacts.
