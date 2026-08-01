# Contracts: Enhanced Language Support & Multi-Request Management

**Feature**: Enhanced Language Support & Multi-Request Management
**Date**: 2026-07-31
**Phase**: Phase 1 - Design & Contracts

## 1. Syntax Highlighting Contract

### Grammar Registration

The extension registers a Tree-sitter grammar for the `http` language via `extension.toml`:

```toml
[grammars.http]
repository = "https://github.com/rest-nvim/tree-sitter-http"
commit = "<pinned-sha>"
```

### Language Configuration Contract

File: `languages/http/config.toml`

```toml
name = "HTTP"
grammar = "http"
path_suffixes = ["http", "rest"]

[comment]
line = "#"
block = { start = "/*", end = "*/" }

[auto_indent]
enabled = false
```

### Highlights Query Contract

File: `languages/http/highlights.scm`

The query file maps Tree-sitter node types to Zed theme scopes. **Invariant**: At least 5 distinct capture groups must be present (method, URL, header name, header value, comment, body).

```scheme
; HTTP method (GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS)
(method) @function.method

; Request target URL
(target_url) @string.special.url

; Header field name (e.g., Content-Type)
(header name: (name) @property)

; Header field value
(header value: (value) @string)

; Comment (line or block)
(comment) @comment

; Request separator (###)
(request_separator) @comment.documentation

; JSON body - trigger embedded language highlighting
(json_body) @string.special

; XML body
(xml_body) @string.special

; GraphQL body
(graphql_body) @string.special
```

### Embedded Language Injection Contract

File: `languages/http/injections.scm`

```scheme
; Inject JSON syntax highlighting into JSON body blocks
(json_body) @injection.content
  (#set! injection.language "json")

; Inject XML syntax highlighting into XML body blocks
(xml_body) @injection.content
  (#set! injection.language "xml")
```

### Acceptance

- Opening any `.http` file produces colored tokens distinguishable by human eye with most Zed themes
- `.rest` files receive identical highlighting
- All query patterns compile without errors when the grammar is loaded
- No crash or error if grammar is unavailable (Zed falls back to plain text)

---

## 2. Multi-Request Parsing Contract

### Interface: `FileContext::parse_file()`

**Input**: `content: &str` (complete file content)

**Algorithm**:
1. Split content into lines
2. Identify `###` separator positions via `find_separators()`
3. Extract blocks: content between file start/first separator, between separators, and last separator/EOF
4. For each non-empty block, call `parse_request_block()`
5. On `parse_request_block()` error: log warning, skip block, continue
6. Assign sequential `file_number` values (0-based) in order of appearance
7. Populate `separator_indexes: HashMap<usize, usize>` mapping separator line → file_number of the request it precedes

**Output**: `Vec<HttpRequest>` where each request has a unique `file_number`

**Contract**:
- File with 3 blocks produces Vec of length 3
- File with 0 blocks (empty/comment-only) produces empty Vec
- Trailing `###` without a following request produces no extra entry
- Malformed blocks are skipped; valid blocks are still parsed
- A warning is logged for each skipped block

**Acceptance**:
```
Given file:
"""
GET https://api.example.com/items/1

###
POST https://api.example.com/items
Content-Type: application/json

{"name": "test"}

###
PUT https://api.example.com/items/1
Content-Type: application/json

{"name": "updated"}
"""

Then parse_file() returns:
- requests.len() == 3
- requests[0].file_number == 0, method == GET, url == "https://api.example.com/items/1"
- requests[1].file_number == 1, method == POST, url == "https://api.example.com/items"
- requests[2].file_number == 2, method == PUT, url == "https://api.example.com/items/1"
- separator_indexes maps line of first "###" → 1, line of second "###" → 2
```

---

## 3. Cursor-Aware Execution Contract

### Interface: `FileContext::find_request_by_number()`

**New method** to complement the existing `find_request_at_cursor()` and `find_nearest_request()`.

**Input**: `file_number: usize`

**Output**: `Option<&HttpRequest>` — the request with matching `file_number`, or None.

**Contract**:
- Returns `Some(&request)` when `file_number` exists in the file context
- Returns `None` when `file_number` is out of range
- O(1) lookup if an internal index is maintained, O(n) worst case

### Execution Flow Contract

```
1. User places cursor in .http file
2. User invokes "Send Request" command
3. Extension reads cursor position (line, column) from Zed editor API
4. Extension reads current file content from Zed buffer API
5. FileContext::new(path, content, language) → parses file
6. FileContext::find_request_at_cursor(cursor) → Option<&HttpRequest>
7. If Some(request):
   a. Extract request content (method, url, headers, body)
   b. Delegate to executor::execute(request)
   c. Display response in terminal
8. If None:
   a. Try find_nearest_request(cursor) as fallback
   b. If still None: display "No requests found" message
   c. If found: proceed to step 7b
```

**Acceptance**:
- Cursor in request #2 of a 3-request file → only request #2 is executed
- Cursor on a `###` line → the following request is executed
- Cursor in empty area before first request → first request is executed (or "No requests found" if file is empty)
- Single-request file (no `###`) → entire file is executed regardless of cursor position

---

## 4. Autocompletion Contract

### LSP Registration

File: `extension.toml`

```toml
[language_servers.kulala-ls]
name = "Kulala LS"
languages = ["HTTP"]
```

### LSP Command Interface

The extension implements `language_server_command()` in `src/lib.rs`:

```rust
fn language_server_command(
    &mut self,
    _language_server_id: &zed::LanguageServerId,
    worktree: &zed::Worktree,
) -> zed::Result<zed::Command>;
```

**Contract**:
- Returns `Ok(Command { command: "kulala-ls", args: ["--stdio"], env: {} })` when `kulala-ls` is on PATH
- Returns `Err("kulala-ls not found. Install with: npm install -g @mistweaverco/kulala-ls")` when not found
- Extension never crashes if LSP is unavailable; Zed handles the error gracefully

### Completion Behavior Contract

When `kulala-ls` is running:
- Typing at the start of a line triggers method completions (GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD)
- Typing on a header line triggers header name completions (Content-Type, Authorization, Accept, User-Agent, Cache-Control, Cookie)
- Typing after `Content-Type: ` triggers MIME type completions (application/json, application/xml, text/plain, etc.)
- Typing after a method triggers URL scheme completions (http://, https://)

**Acceptance**:
- `GE` at line start → suggestion list includes `GET`
- `Cont` on a header line → suggestion list includes `Content-Type`
- `app` after `Content-Type: ` → suggestion list includes `application/json`
- LSP crash or missing → extension continues functioning (no completion, no crash)

---

## 5. File Formatting Contract

### Wrapper Script Interface

File: `scripts/kulala-fmt-stdin`

```bash
#!/bin/bash
# Wrapper for kulala-fmt that supports stdin → stdout formatting
# Required because kulala-fmt operates on file paths only
set -e
tmp=$(mktemp --suffix=.http)
trap 'rm -f "$tmp"' EXIT
cat > "$tmp"
kulala-fmt format "$tmp"
cat "$tmp"
```

**Contract**:
- Reads complete buffer content from stdin
- Creates a temporary `.http` file
- Runs `kulala-fmt format <tempfile>`
- Outputs formatted content to stdout
- Cleans up temp file on exit (success or failure)

### User Configuration Contract

Documented in `USAGE.md` — the user adds to their `settings.json`:

```json
{
  "languages": {
    "HTTP": {
      "formatter": {
        "external": {
          "command": "/path/to/zed-rest-client/scripts/kulala-fmt-stdin",
          "arguments": []
        }
      },
      "format_on_save": "on"
    }
  }
}
```

**Contract**:
- Formatting is opt-in (user configures their own settings.json)
- Format-on-save is optional (user preference)
- Buffer is only modified if formatter exits with code 0
- Cursor position is preserved (Zed handles this via diff)
- If `kulala-fmt-stdin` is not found or not executable, Zed shows an error message

**Acceptance**:
- Running format on a messy `.http` file produces clean, consistently-spaced output
- Headers aligned, spacing normalized, bodies properly indented
- Malformed file → formatter error → buffer unchanged → warning displayed
- Tool missing → clear error message, buffer unchanged
