# Feature Specification: Native HTTP Execution Engine & Integrated Response Viewer

**Feature Branch**: `003-native-http-engine`

**Created**: 2026-08-01

**Status**: Draft

**Input**: User description: "Native HTTP Execution Engine & Integrated Response Viewer — move execution from delegated CLI tools (httpYac/kulala_cli) into a native Rust HTTP client built directly into the extension, with a dedicated, rich response viewing experience that replaces terminal output."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Execute Requests via Native HTTP Engine (Priority: P1)

As a developer, I want the extension to execute HTTP requests using a built-in engine so that I no longer need external CLIs installed on my machine. The engine must support GET, POST, PUT, DELETE, PATCH, OPTIONS, and HEAD methods.

**Why this priority**: This is the foundation of the entire feature. Without native HTTP execution, there is no response to view, no request to cancel, and no body to save. It also directly delivers on the constitution's Native Zed Integration principle by removing the external CLI dependency.

**Independent Test**: Can be fully tested by opening any `.http` file, sending a request via keybinding or CodeLens, and verifying that the request reaches the target server and receives a response — without any CLI tool installed on the system.

**Acceptance Scenarios**:

1. **Given** a `.http` file with a valid GET request to a reachable endpoint, **When** the user triggers "Send Request", **Then** the request is dispatched natively and a response is received within 30 seconds.
2. **Given** a `.http` file with a valid POST request containing a JSON body, **When** the user triggers "Send Request", **Then** the correct HTTP method and body are transmitted and a response is returned.
3. **Given** httpYac/kulala_cli are NOT installed on the system, **When** the user sends any supported HTTP method, **Then** the request executes successfully without error.
4. **Given** a request to an unreachable or non-existent domain, **When** the user sends the request, **Then** a clear, user-friendly error message describing the failure (DNS, connection refused, or timeout) is displayed within 5 seconds.

---

### User Story 2 - View Response in a Dedicated Panel (Priority: P1)

As a developer, I want to see the response (status line, headers, and body) in a dedicated, non-terminal UI panel so that I can inspect results without leaving my editing context. The panel must be accessible via a keybinding and stay open while I edit my `.http` file.

**Why this priority**: The response viewer is the other half of the core value proposition. Without a proper viewer, users would have no way to inspect results. Paired with the native engine (Story 1), these two stories constitute the minimum viable product for this feature.

**Independent Test**: Can be tested by sending a request and verifying that a dedicated panel appears (not terminal output) showing the status code, headers, response time, and body.

**Acceptance Scenarios**:

1. **Given** a request has been sent and a response received, **When** the response is ready, **Then** a dedicated response panel opens automatically displaying the status code (color-coded: green for 2xx, yellow for 3xx, red for 4xx/5xx).
2. **Given** the response panel is open, **When** the user switches focus back to the `.http` editor, **Then** the response panel remains visible and does not close or lose its content.
3. **Given** a response has been received, **When** the user inspects the panel, **Then** all response headers are displayed as formatted key-value pairs.
4. **Given** a response has been received, **When** the user inspects the panel, **Then** the response time in milliseconds is shown.

---

### User Story 3 - Syntax-Highlighted Response Body with JSON Tree (Priority: P2)

As a developer, I want the response body to be syntax-highlighted based on its Content-Type and for JSON responses to be displayed as a collapsible/expandable tree so that I can easily explore nested structures.

**Why this priority**: This significantly enhances usability for API developers who frequently work with JSON responses. However, a basic body display (Story 2) provides sufficient value for the initial release; this story adds the polish that makes the viewer truly useful.

**Independent Test**: Can be tested by sending a request to an endpoint that returns JSON, XML, or HTML and verifying that the body is rendered with appropriate syntax highlighting and that JSON objects/arrays can be expanded and collapsed.

**Acceptance Scenarios**:

1. **Given** a response with Content-Type `application/json`, **When** the response loads in the panel, **Then** the body is rendered as an interactive tree where objects and arrays have expand/collapse toggles.
2. **Given** a response with Content-Type `text/xml` or `application/xml`, **When** the response loads, **Then** the body is displayed with XML syntax highlighting.
3. **Given** a response with Content-Type `text/html`, **When** the response loads, **Then** the body is displayed with HTML syntax highlighting.
4. **Given** a response with Content-Type `text/plain` or an unrecognized type, **When** the response loads, **Then** the body is displayed as plain formatted text without errors.

---

### User Story 4 - Cancel In-Flight Requests (Priority: P2)

As a developer, I want to cancel an in-flight request so that I am not blocked waiting for a slow or stuck endpoint.

**Why this priority**: Cancellation is a critical usability feature, especially for developers testing unreliable endpoints. However, a developer can still work productively without it (by waiting for timeouts), making it P2 rather than P1.

**Independent Test**: Can be tested by sending a request to a slow endpoint and triggering the cancel action before the response arrives, verifying that the request stops and the panel shows a cancellation message within 1 second.

**Acceptance Scenarios**:

1. **Given** a request is in flight, **When** the user triggers the "Cancel Request" command or clicks a cancel button in the panel, **Then** the request is aborted and the panel displays "Request cancelled" within 1 second.
2. **Given** no request is in flight, **When** the user triggers "Cancel Request", **Then** no error occurs and nothing happens (graceful no-op).

---

### User Story 5 - Re-run Last Request via Keyboard (Priority: P3)

As a developer, I want to quickly re-run the last request or the request under my cursor without moving my hands from the keyboard so that I can iterate rapidly.

**Why this priority**: This is a quality-of-life improvement that accelerates workflows. It depends on Stories 1-2 being implemented but can be delivered independently afterward.

**Independent Test**: Can be tested by sending a request, then pressing the re-run keybinding and verifying that the same request is sent again without re-selecting it in the editor.

**Acceptance Scenarios**:

1. **Given** a request was previously sent, **When** the user triggers "Re-run Last Request", **Then** the exact same request (method, URL, headers, body) is sent again and a new response is displayed.
2. **Given** the cursor is positioned within a different request in the `.http` file, **When** the user triggers "Re-run Last Request", **Then** the previously sent request is re-sent, not the one under the cursor.

---

### User Story 6 - Save Response Body to Disk (Priority: P3)

As a developer, I want to save the response body to a file on disk so that I can persist results for later analysis or sharing.

**Why this priority**: Save-to-file is a useful convenience but not essential for the core request/response workflow. It can be added after the primary execution and viewing features are stable.

**Independent Test**: Can be tested by sending a request, triggering "Save Response", and verifying that a file is created with the correct content and an appropriate default filename derived from the URL or timestamp.

**Acceptance Scenarios**:

1. **Given** a response is displayed in the panel, **When** the user triggers "Save Response", **Then** the user is prompted to choose a save location with a default filename that includes the response timestamp.
2. **Given** the user confirms the save, **When** the file is written, **Then** the file contains the exact response body and has an appropriate extension based on the Content-Type (`.json`, `.xml`, `.html`, `.txt`).

---

### Edge Cases

- What happens when a request URL is malformed (e.g., missing protocol, invalid characters)? The system must display a user-friendly error message rather than crashing or showing raw error output.
- How does the system handle extremely large response bodies (e.g., multi-gigabyte downloads)? The system must stream or truncate responses to avoid memory exhaustion, and display a warning if the response exceeds a reasonable size limit.
- What happens when the response Content-Type header is missing or unrecognized? The body is rendered as plain text with no syntax highlighting.
- How does the system handle multiple concurrent requests from the same editor? Each request must be independent; starting a new request must not corrupt the display of a prior response.
- What happens if the local web server for the response panel fails to start (port conflict, permission error)? The system must gracefully fall back to a terminal-based display with a clear message explaining the fallback.
- How does the system handle TLS/SSL certificate errors (expired, self-signed, mismatched host)? The system must display a clear, actionable error message. Disabling verification may be offered as a user-configurable option (disabled by default for security).
- What happens if the user closes the response panel while a request is in flight? The request continues in the background; the panel re-opens or updates when the response arrives.
- How does the system behave when the response body is binary (image, PDF, etc.) rather than text? The body is displayed as a hex dump or a "Binary content (X bytes) — save to view" placeholder message.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST execute HTTP requests natively using the built-in engine without requiring external CLI tools for GET, POST, PUT, DELETE, PATCH, OPTIONS, and HEAD methods.
- **FR-002**: System MUST support a configurable fallback to CLI-based execution (httpYac/kulala_cli) for users who prefer the legacy mode.
- **FR-003**: System MUST display a dedicated response panel (not terminal output) that shows the HTTP status code, response time in milliseconds, all response headers as formatted key-value pairs, and the response body.
- **FR-004**: System MUST color-code the status code display: green for 2xx, yellow for 3xx, red for 4xx and 5xx.
- **FR-005**: System MUST provide a "Send Request" command accessible via a configurable keybinding (default `Ctrl+Shift+R`) and CodeLens click.
- **FR-006**: System MUST provide a "Re-run Last Request" command accessible via a configurable keybinding (default `Ctrl+Shift+Enter`) that resends the exact last request without requiring re-selection.
- **FR-007**: System MUST syntax-highlight response bodies based on the Content-Type header, supporting JSON (with interactive collapsible/expandable tree view), XML, HTML, and plain text formats.
- **FR-008**: System MUST provide a "Cancel Request" command (via keybinding `Ctrl+Shift+C` or button in the response panel) that aborts the in-flight request within 1 second.
- **FR-009**: System MUST provide a "Save Response" command (via keybinding `Ctrl+Shift+S` or button in the panel) that prompts the user for a save location and writes the response body with an appropriate file extension derived from the Content-Type.
- **FR-010**: System MUST handle all error conditions with user-friendly messages: DNS resolution failures, connection refused, TLS/SSL errors, timeouts, and malformed URLs. No raw error output may leak to the user.
- **FR-011**: System MUST apply a default request timeout of 30 seconds, configurable by the user.
- **FR-012**: System MUST run all HTTP request execution asynchronously on a background task without blocking the editor UI thread.
- **FR-013**: System MUST automatically decompress gzip, deflate, and brotli-encoded response bodies.
- **FR-014**: The response panel MUST remain open and visible while the user continues editing the `.http` file in the main editor area.

### Key Entities

- **HTTP Request**: Represents a parsed request extracted from a `.http` file. Contains method (GET, POST, PUT, DELETE, PATCH, OPTIONS, HEAD), target URL, headers (key-value pairs), and optional body.
- **HTTP Response**: Represents the result of an executed request. Contains status code, response time (milliseconds), headers (key-value pairs), body (raw bytes), and derived body content type.
- **Response Panel Session**: Represents a single viewing session associated with the active `.http` file. Contains the most recent request and response, the panel visibility state, and the in-flight request handle for cancellation support.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Users can execute a valid HTTP request and see a formatted response in the dedicated panel in under 5 seconds (excluding network latency).
- **SC-002**: Cancellation of an in-flight request completes within 1 second of user action.
- **SC-003**: 100% of common HTTP error conditions (DNS failure, connection refused, timeout, SSL error, malformed URL) produce a user-friendly message rather than raw error output.
- **SC-004**: The response panel remains usable (no freezing, no data loss) when switching between the panel and the editor across 10 successive request/response cycles.
- **SC-005**: JSON response bodies with nesting depth of up to 10 levels are displayed as an interactive tree where each level can be independently expanded and collapsed without performance degradation.
- **SC-006**: 90% or greater test coverage is achieved for all HTTP engine modules (request construction, response parsing, error handling).
- **SC-007**: Users can successfully send, view, save, and re-run requests without any external CLI tool installed on their system.

## Assumptions

- Zed extensions can run background Tokio tasks without blocking the editor UI thread.
- The LSP + local web server approach for the response panel is viable given Zed's current extension API limitations. A small HTML server on localhost will render the response view, and Zed's internal browser or external browser can display it.
- The extension can access or implement a basic key-value configuration store to persist user preferences such as default timeout and fallback CLI mode.
- Users have a modern web browser available for rendering the HTML-based response panel if Zed's internal browser is insufficient.
- Syntax highlighting for JSON, XML, and HTML can be achieved via client-side JavaScript libraries embedded in the HTML response view.
- The extension runs on the same machine as the developer (localhost), so the local web server does not need authentication or encryption.
- Existing `.http` file parsing from earlier features (001, 002) correctly extracts method, URL, headers, and body — this feature builds on that foundation rather than replacing it.
- The default save location for responses is the system's Downloads directory, with the option for the user to choose a different location.
- CLI fallback mode retains the existing CLI execution path and can be toggled via configuration without code changes to the new native engine.

## Technical Decision: Response Panel Implementation

The response panel will use the **LSP + Local Web Server** approach as the primary implementation strategy. A lightweight HTTP server will be spawned on a random local port, serving an HTML page that renders the response with status codes, headers, a JSON tree viewer, and syntax highlighting. Zed will open this page in its internal browser if available, or in the system's default external browser as a fallback.

**Rationale**: Zed's Visual Extension API is not yet stable enough to build a native panel with custom UI rendering. The local server approach provides immediate, rich UI capabilities (HTML/CSS/JS) with proven libraries for JSON tree viewing and syntax highlighting. This approach also decouples the UI rendering from the extension's Rust code, making it easier to iterate on the response viewer independently.

**Fallback Plan**: If the local server approach proves unreliable (port conflicts, browser integration issues), the system will fall back to a prettified terminal output — but this is acknowledged as a temporary solution until Zed's native view API matures.

## Constitution Alignment

| Principle | How This Feature Aligns |
|:---|:---|
| **Native Zed Integration** | Eliminates CLI dependency; executes HTTP requests directly in Rust via `reqwest`. This directly fulfills the constitutional mandate to "prioritize native Rust execution over delegating to external CLIs." |
| **Zero-Compromise Quality** | Comprehensive error handling for all HTTP failure modes; every error produces user-friendly messages. All engine code will have ≥90% test coverage per the 90% Rule. |
| **Spec-First Execution** | HTTP methods map to OpenAPI-style operation types; request parsing builds on existing `.http` syntax parsing (Feature 001). |
| **Living Documentation** | README.md, USAGE.md, ARCHITECTURE.md, and CHANGELOG.md will all be updated with this feature. |
| **TDD Mandate** | All HTTP engine code (request construction, response parsing, error handling) will be developed following the Red-Green-Refactor cycle. |
