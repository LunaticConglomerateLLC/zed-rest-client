# Quickstart: Enhanced Language Support & Multi-Request Management

**Feature**: Enhanced Language Support & Multi-Request Management
**Date**: 2026-07-31
**Phase**: Phase 1 - Design & Contracts

## Purpose

This document provides runnable validation scenarios that prove Feature #2 (Enhanced Language Support & Multi-Request Management) works end-to-end. Use these scenarios to verify that each user story delivers its intended value before declaring the feature complete.

## Prerequisites

1. **Zed editor** installed (latest stable)
2. **Phase 1 foundation** complete (all tests passing, extension compiles)
3. **Node.js** installed (for `kulala-ls` and `kulala-fmt`)
4. **Optional tools** (graceful fallback if missing):
   - `kulala-ls`: `npm install -g @mistweaverco/kulala-ls`
   - `kulala-fmt`: `npm install -g @mistweaverco/kulala-fmt`
   - `httpYac`: `npm install -g httpyac` (from Phase 1)

## Setup Commands

```bash
# Ensure Phase 1 tests still pass
cargo test

# Build the extension (WASM target for Zed)
cargo build --target wasm32-wasi

# Verify extension.toml is valid (Zed validates on load)

# Verify language config is in the correct format
ls languages/http/config.toml
ls languages/http/highlights.scm
ls languages/http/injections.scm
```

## Validation Scenarios

### Scenario 1: Syntax Highlighting (User Story 2.1)

**Objective**: Verify that `.http` files display syntax highlighting with at least 5 distinct token types.

**Steps**:
1. Create a test file `test-highlight.http`:
```http
# Get users list
GET https://api.example.com/users HTTP/1.1
Authorization: Bearer token123
Accept: application/json

###
# Create user
POST https://api.example.com/users HTTP/1.1
Content-Type: application/json

{
  "name": "John Doe",
  "email": "john@example.com"
}

###
# Update user
PUT https://api.example.com/users/1 HTTP/1.1
Content-Type: application/xml

<user>
  <name>Jane Doe</name>
</user>
```
2. Open the file in Zed
3. **Verify visually**:
   - `GET`, `POST`, `PUT` are highlighted as method/keyword colors
   - URLs are highlighted in URL string color
   - `Authorization:`, `Accept:`, `Content-Type:` are highlighted as property/attribute colors
   - `Bearer token123`, `application/json` are highlighted as value string colors
   - `# Get users list` comments are dimmed/muted
   - JSON body `{ ... }` has JSON syntax highlighting (keys vs values)
   - XML body `<user>...</user>` has XML tag highlighting
   - `###` separators are visually distinct/dimmed

**Expected Outcome**: At least 5 distinct colors visible, matching or exceeding Phase 1's placeholder highlighting.

---

### Scenario 2: Multi-Request File Parsing (User Story 2.2)

**Objective**: Verify that `parse_file()` correctly splits a file into independent request blocks.

**Automated test** (run via `cargo test`):

```rust
// Test: parse_file_splits_correctly
// Given a file with 3 ###-separated requests
// When parse_file() is called
// Then 3 request objects are produced with correct file_numbers

let content = r#"GET https://api.example.com/items/1

###
POST https://api.example.com/items
Content-Type: application/json

{"name": "test"}

###
PUT https://api.example.com/items/1
Content-Type: application/json

{"name": "updated"}"#;

let fc = FileContext::new("test.http".into(), content.into(), "http".into());
assert_eq!(fc.requests.len(), 3);
assert_eq!(fc.requests[0].file_number, 0);
assert_eq!(fc.requests[1].file_number, 1);
assert_eq!(fc.requests[2].file_number, 2);
```

**Expected Outcome**: Test passes. `fc.requests` contains 3 entries with stable ordering.

**Edge case tests** (also automated):
- Empty file → 0 requests
- Comment-only file → 0 requests
- Single request (no `###`) → 1 request
- Trailing `###` → no extra empty request

---

### Scenario 3: Cursor-Aware Request Execution (User Story 2.3)

**Objective**: Verify that the "Send Request" command executes only the request under the cursor.

**Automated test** (run via `cargo test`):

```rust
// Test: cursor_in_request_2_executes_only_request_2
// Given a file with 3 requests
// When cursor is placed inside request #2
// Then find_request_at_cursor returns request #2

let content = r#"GET https://api.example.com/first

###
POST https://api.example.com/second
Content-Type: application/json

{"key": "value"}

###
PUT https://api.example.com/third"#;

let fc = FileContext::new("test.http".into(), content.into(), "http".into());

// Cursor on line 3 (inside request #2 block)
let cursor = CursorPosition::new(3, 0);
let found = fc.find_request_at_cursor(cursor);
assert!(found.is_some());
assert_eq!(found.unwrap().file_number, 1); // file_number 1 = second request

// Cursor on line 0 (inside request #1)
let cursor = CursorPosition::new(0, 0);
let found = fc.find_request_at_cursor(cursor);
assert!(found.is_some());
assert_eq!(found.unwrap().file_number, 0);
```

**Manual verification** (if executor is wired):
1. Open a file with 3 `###`-separated requests
2. Place cursor in request #2
3. Run `:Send Request` from command palette
4. Verify only request #2's output appears in terminal

**Expected Outcome**: Tests pass. Only the target request is extracted.

---

### Scenario 4: Intelligent Autocompletion (User Story 2.4)

**Objective**: Verify that `kulala-ls` provides context-aware completions.

**Prerequisites**: `kulala-ls` must be installed and on PATH.

**Manual verification**:
1. Open a `.http` file in Zed
2. On a new line, type `PO` → verify `POST` appears in completion list
3. After the URL, on a new line type `Cont` → verify `Content-Type` appears
4. On a header value line starting with `Content-Type: `, type `app` → verify `application/json` appears

**Automated test** (verifies graceful fallback):
```rust
// Test: missing_lsp_does_not_crash_extension
// Given kulala-ls is NOT installed
// When the extension is loaded
// Then extension still initializes and no crash occurs
// (Implementation: verify language_server_command returns an Error, not panic)
```

**Verify graceful fallback**:
```bash
# Temporarily remove kulala-ls from PATH
which kulala-ls  # Should return empty
# Open .http file in Zed → no completion menu, no crash
```

**Expected Outcome**: Completions work when LSP is available; editor continues normally when LSP is missing.

---

### Scenario 5: File Formatting (User Story 2.5)

**Objective**: Verify that `kulala-fmt` formats `.http` files correctly via the wrapper script.

**Setup**:
```bash
# Make wrapper executable
chmod +x scripts/kulala-fmt-stdin

# Test the wrapper standalone
echo 'POST https://api.example.com/test

Content-Type: application/json

{"key":"value"}' | scripts/kulala-fmt-stdin
```

**Manual verification**:
1. Configure Zed's `settings.json` with the formatter block (see contracts.md)
2. Create a messy `.http` file with inconsistent spacing
3. Run `Format Document` command
4. Verify buffer is replaced with clean formatted content
5. Verify cursor position is preserved (cursor stays on/near the same line)

**Error handling tests**:
```bash
# Test with malformed input (wrapper should not modify buffer)
echo 'not a valid http request at all' | scripts/kulala-fmt-stdin
# Expected: wrapper script exits with non-zero, extension shows error, buffer unchanged
```

**Expected Outcome**: Messy file becomes cleanly formatted. Malformed files produce errors without corruption. Cursor position is preserved.

---

## Full Integration Test (End-to-End)

If all components are wired:

1. Create `test-full.http` with 3 requests (GET, POST with JSON body, PUT with XML body)
2. Open in Zed → verify syntax highlighting is active
3. Place cursor in the POST request → verify `POST` appears in completion if you start typing a method
4. Run `:Send Request` → verify only the POST request is executed (check terminal output)
5. Mess up the formatting (add random spaces) → run `Format Document` → verify cleanup
6. Delete line between two `###` separators → verify file still parses correctly (2 valid requests, no crash)

**Expected Outcome**: All 5 user stories work together seamlessly. No crashes, no data loss.

---

## Rollback / Cleanup

```bash
# Remove optional tools (tests graceful fallback)
which kulala-ls && npm uninstall -g @mistweaverco/kulala-ls || true
which kulala-fmt && npm uninstall -g @mistweaverco/kulala-fmt || true

# Reset extension state
cargo clean
cargo build
```

## References

- [spec.md](./spec.md) — Feature specification
- [plan.md](./plan.md) — Implementation plan
- [data-model.md](./data-model.md) — Data model and entity definitions
- [contracts/contracts.md](./contracts/contracts.md) — Interface contracts
- [research.md](./research.md) — Technical research and decisions
