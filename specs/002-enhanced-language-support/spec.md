# Feature Specification: Enhanced Language Support & Multi-Request Management

**Feature Branch**: `002-enhanced-language-support`

**Created**: 2026-07-31

**Status**: Draft

**Input**: User description: "Enhanced Language Support & Multi-Request Management: syntax highlighting, multi-request file parsing via `###` delimiter, cursor-aware request execution, intelligent autocompletion, and file formatting for `.http` files."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Syntax Highlighting for `.http` and `.rest` Files (Priority: P1)

A developer opens a `.http` or `.rest` file in Zed and immediately sees color-coded syntax: HTTP methods (GET, POST) in one color, URLs in another, header keys and values visually distinct, comments dimmed, and request bodies (JSON, XML, plain text) highlighted according to their content type. This visual scaffolding makes scanning and editing requests fast, accurate, and pleasant — without it, the editor is just a plain text notepad.

**Why this priority**: Syntax highlighting is the foundational editing experience. Without it, every other feature (autocompletion, formatting, multi-request parsing) operates in a "blind" editor. It delivers immediate value the moment a user opens any `.http` file.

**Independent Test**: Open any `.http` file containing a request with a method, URL, headers, a body, and a comment. Verify that at least 5 distinct token types are colored differently. This can be verified purely by visual inspection without any other feature being present.

**Acceptance Scenarios**:

1. **Given** a `.http` file with a line `GET https://api.example.com/users`, **When** the file is opened in Zed, **Then** `GET` is highlighted in the "method" color and the URL `https://api.example.com/users` is highlighted in the "URL" color.
2. **Given** a `.http` file containing a comment line `# This is a comment` or `// This is a comment`, **When** the file is opened, **Then** the entire comment line is rendered in a dimmed/muted color.
3. **Given** a `.http` file with headers `Content-Type: application/json` and `Authorization: Bearer token`, **When** the file is opened, **Then** header keys (`Content-Type`, `Authorization`) and header values are visually distinct from each other and from other token types.
4. **Given** a `.http` file containing a JSON body between `{` and `}`, **When** the file is opened, **Then** the JSON body is highlighted with JSON syntax rules (keys, string values, numbers, booleans).
5. **Given** a `.rest` file (alternate extension), **When** the file is opened, **Then** it receives the same syntax highlighting as a `.http` file.

---

### User Story 2 - Multi-Request File Parsing (Priority: P1)

A developer defines 3 independent API requests in a single `.http` file, separated by the standard `###` delimiter. The extension parses the file and recognizes each block as a discrete, self-contained request with its own method, URL, headers, and body. The developer can see in the editor UI (or status bar) how many requests are in the file and which one is currently active.

**Why this priority**: Multi-request files are the standard workflow for API testing (e.g., one file per resource with CRUD operations). Without this, users must maintain one file per request, which is impractical for real-world API development. It's a foundational capability that request execution and autocompletion build upon.

**Independent Test**: Open a file with 3 `###`-separated request blocks. Verify that the extension's internal state reports exactly 3 request objects. No other feature (syntax highlighting, execution, autocompletion) is required to validate this.

**Acceptance Scenarios**:

1. **Given** a file with 3 request blocks separated by `###`, **When** the file is parsed, **Then** 3 independent request objects are produced, each containing its own method, URL, headers, and body.
2. **Given** a file with a single request and no `###` delimiter, **When** the file is parsed, **Then** exactly 1 request object is produced containing the entire file content.
3. **Given** a file where a request block after `###` has no method or URL (empty or comment-only), **When** the file is parsed, **Then** that block is skipped gracefully and a warning is logged without crashing the extension.
4. **Given** a file with `###` delimiters where the first "block" is empty (file starts with `###`), **When** the file is parsed, **Then** the empty leading block is ignored and subsequent valid blocks are correctly parsed.

---

### User Story 3 - Cursor-Aware Request Execution (Priority: P1)

A developer places their text cursor anywhere within the second of three request blocks in a `.http` file and invokes the "Send Request" command. The extension detects the cursor position, identifies the enclosing request block (from the preceding `###` to the next `###` or end of file), extracts only that block's content, and sends it for execution. The first and third requests are completely unaffected.

**Why this priority**: This is the primary user interaction — sending a specific request. Combined with multi-request parsing, it unlocks the core workflow: edit multiple requests in one file, send any one of them instantly. Without cursor awareness, users would need to select text manually or maintain separate files.

**Independent Test**: Create a file with 3 requests. Place the cursor in request #2, run the send command, and verify that only the content of request #2 is passed to the HTTP engine.

**Acceptance Scenarios**:

1. **Given** a file with 3 `###`-separated requests and the cursor placed inside request #2 (anywhere between the method line and the next `###`), **When** the send command is invoked, **Then** only request #2's content is extracted and sent for execution.
2. **Given** a file with 3 `###`-separated requests and the cursor placed on the `###` delimiter line itself, **When** the send command is invoked, **Then** the request immediately following that delimiter is executed.
3. **Given** a file with 3 `###`-separated requests and the cursor placed in the empty area before the first `###`, **When** the send command is invoked, **Then** the first valid request is executed (or a clear message is shown if no request exists).
4. **Given** a file with 1 request (no `###` delimiters) and the cursor anywhere in the file, **When** the send command is invoked, **Then** the entire file's request is executed.

---

### User Story 4 - Intelligent Autocompletion (Priority: P2)

A developer typing a new request line in a `.http` file begins typing `PO` and sees a completion list with `POST`, `PATCH`, and `OPTIONS`. After writing the URL and starting a header line with `Cont`, they see `Content-Type` appear as a suggestion. When setting a header value with `application/`, they see MIME type completions like `application/json`, `application/xml`, etc. Completions are context-aware: method completions at line start, header name completions on header lines, and MIME type completions after recognized header keys.

**Why this priority**: Autocompletion is a productivity multiplier that reduces typos and mental lookup of header names and MIME types. It's P2 because it enhances the editing experience but is not a blocker for the core send-request workflow. Syntax highlighting (P1) and request execution (P1) must work first.

**Independent Test**: Open a `.http` file, type `GE`, and verify that `GET` appears in the completion list. Type `Content-` on a header line and verify that `Content-Type` appears. These can be tested independently by faking keystrokes or inspecting the completion provider's suggestion list.

**Acceptance Scenarios**:

1. **Given** an empty line in a `.http` file, **When** the user types `P`, **Then** the completion list includes `POST`, `PUT`, and `PATCH`.
2. **Given** a header line after the URL, **When** the user types `Auth`, **Then** `Authorization` appears in the completion list.
3. **Given** a header line with `Content-Type: `, **When** the user types `app`, **Then** `application/json`, `application/xml`, and `application/x-www-form-urlencoded` appear in the completion list.
4. **Given** any non-header context (e.g., request body), **When** the user types text, **Then** method and header completions are not suggested (context-appropriate filtering).

---

### User Story 5 - File Formatting (Priority: P3)

A developer has a messy `.http` file with inconsistent spacing, misaligned headers, and poorly indented bodies. They trigger the "Format Document" command (or rely on format-on-save). The extension shells out to `kulala-fmt`, passes the current buffer content, and replaces the buffer with the formatted output. The cursor position is preserved. If `kulala-fmt` is not installed, a clear error message tells the developer how to install it.

**Why this priority**: Formatting is a polish feature. It's valuable for team consistency and readability but is entirely optional for the core request-testing workflow. Many developers format files manually or rely on external tools. It's P3 because the extension is fully functional without it.

**Independent Test**: Create a messy `.http` file with irregular spacing. Run the format command. Verify the buffer content is replaced with the formatted version and the cursor position is maintained.

**Acceptance Scenarios**:

1. **Given** a `.http` file with inconsistent header indentation and spacing, **When** the format command is triggered manually, **Then** the buffer content is replaced with `kulala-fmt`'s output, and headers are aligned with consistent spacing.
2. **Given** a `.http` file and format-on-save is enabled, **When** the file is saved, **Then** it is automatically formatted before being written to disk.
3. **Given** `kulala-fmt` is not installed or not in PATH, **When** the format command is triggered, **Then** a clear error message is displayed indicating the tool is missing and how to install it.
4. **Given** a `.http` file that `kulala-fmt` fails to parse (malformed), **When** the format command is triggered, **Then** the buffer is NOT modified and a warning is logged or displayed to the user.

---

### Edge Cases

- **Empty file**: What happens when a `.http` file has zero bytes? The parser should produce zero request objects, send command should show a message ("No requests found"), and syntax highlighting should have no effect.
- **Only comments and whitespace**: A file containing only comment lines and blank lines should produce zero request objects.
- **Trailing `###` without a following request**: The parser should not create an empty request object for content after the final `###`.
- **Very large files**: Files with hundreds of `###`-delimited requests should parse without noticeable delay and the editor should remain responsive.
- **Mixed line endings (CRLF vs LF)**: The parser, highlighter, and formatter should handle both Windows and Unix line endings correctly.
- **Request body with `###` inside a string**: A JSON body containing a string value `"###"` should NOT be interpreted as a request delimiter.
- **Non-ASCII characters in URLs and headers**: The parser, syntax highlighter, and formatter should handle Unicode characters in URLs, header values, and request bodies without errors.
- **Formatting on an unsaved/new buffer**: If the user triggers formatting on a buffer without a file path, the extension should handle this gracefully (e.g., show a warning or save first).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST provide syntax highlighting for `.http` and `.rest` files that visually distinguishes HTTP methods, URLs, header keys, header values, comments, and request bodies (at least 5 distinct token types).
- **FR-002**: System MUST parse `.http` files and split content into independent request blocks at each `###` delimiter.
- **FR-003**: System MUST detect the request block under the user's cursor position and extract only that block's content when the "Send Request" command is invoked.
- **FR-004**: System MUST offer autocompletion suggestions for HTTP methods (GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD) at the start of a request line.
- **FR-005**: System MUST offer autocompletion suggestions for common HTTP headers (Content-Type, Authorization, Accept, User-Agent, Cache-Control, Cookie) on header lines.
- **FR-006**: System MUST offer autocompletion suggestions for common MIME types (application/json, application/xml, text/plain, application/x-www-form-urlencoded, multipart/form-data) when typing header values.
- **FR-007**: System MUST support formatting `.http` files via the `kulala-fmt` formatter, replacing the buffer content with the formatted output.
- **FR-008**: System MUST provide a clear error message when `kulala-fmt` is not found in the system PATH.
- **FR-009**: System MUST handle malformed requests gracefully: skip invalid blocks during parsing, log warnings, and never crash the extension.
- **FR-010**: System MUST preserve cursor position after formatting operations.
- **FR-011**: System MUST support both `.http` and `.rest` file extensions with identical feature behavior (highlighting, parsing, completion, formatting).
- **FR-012**: System MUST update project documentation (README.md, USAGE.md) to reflect all new features in this specification.

### Key Entities

- **HTTP Request Block**: A parsed unit representing a single HTTP request, containing the HTTP method, URL, headers (key-value pairs), and optional body text. Delineated by `###` delimiters or file boundaries. Identified by its position (line range) within the source file.
- **Completion Item**: A suggestion entry for autocompletion, consisting of a label (display text), an optional detail/description, and a kind (method, header, or MIME type). Context determines which items are offered.
- **Token Type**: A classification assigned to ranges of text in the source file for syntax highlighting, including but not limited to: method, url, header-key, header-value, comment, string-body.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Users can visually identify at least 5 distinct token types (method, URL, header key, header value, comment) in a `.http` file without reading the raw text — verified by color differentiation alone.
- **SC-002**: A file with 3 `###`-separated request blocks produces exactly 3 independent request objects when parsed — verified by automated test counting.
- **SC-003**: Placing the cursor in request #2 of a 3-request file and invoking the send command executes only request #2 in 100% of attempts — verified by automated test.
- **SC-004**: As a user begins typing an HTTP method, header name, or MIME type, relevant completion suggestions appear promptly and the user can select the intended item without typing the full name — verified by completing each category with no more than 3 characters typed.
- **SC-005**: Running the format command on a malformed `.http` file results in either a clean formatted output or a non-destructive error message — the extension never crashes or corrupts the buffer.
- **SC-006**: A developer can install the extension, open a `.http` file, and send a specific request from a multi-request file within 5 minutes of first use — verified by new-user walkthrough timing.
- **SC-007**: All parser, formatter, and completion code paths achieve at least 90% test coverage — verified by automated coverage tooling.

## Assumptions

- The `httpYac` CLI (or `kulala-fmt`) is available for formatting; the extension does not bundle or install it automatically.
- The existing "Send Request" command from Phase 1 (basic HTTP request execution) already exists and this feature builds on top of it.
- The file encoding is assumed to be UTF-8 for all `.http` and `.rest` files.
- Users will have `.http` and `.rest` files associated with the extension's language definition in Zed.
- The `###` delimiter usage follows the VSCode REST Client convention: each `###` starts a new request block, and content before the first `###` is the first request.
- The line-based state machine is "good enough" for Phase 2; a full grammar-based parser is deferred to a future phase.
- Documentation updates (README.md, USAGE.md, CHANGELOG.md) are required per the constitution's "Docs or it didn't happen" policy as part of this feature's implementation.
- Test-Driven Development is required per the constitution: failing tests must be written and observed to fail before production code is written.
