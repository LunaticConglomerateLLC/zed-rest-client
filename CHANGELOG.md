# Changelog

All notable changes to the zed-rest-client Zed extension.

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