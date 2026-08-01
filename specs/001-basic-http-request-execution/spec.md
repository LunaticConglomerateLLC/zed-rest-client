# Feature Specification: Basic HTTP Request Execution

**Feature Branch**: `002-basic-http-request-execution`

**Created**: 2026-07-27

**Status**: Draft

**Input**: User description: "MVP Phase 1 of the Zed REST Client. The absolute first deliverable feature is: Basic HTTP Request Execution."

## Clarifications

### Session 2026-07-27

- Q: What scope and enforcement should the TDD mandate cover? → A: Strict TDD (Red-Green-Refactor) for ALL production code changes (new features, bug fixes, refactors); CI rejects PRs adding production code without a corresponding failing-first test.

## User Scenarios & Testing _(mandatory)_

### User Story 1 - Execute Simple GET Request (Priority: P1)

As a developer, I want to send a simple HTTP GET request by placing my cursor on a request line in a `.http` file and invoking a command so that I can quickly test APIs without leaving my editor.

**Why this priority**: This is the foundational capability that enables all API testing functionality. Without basic request execution, the extension provides no value to users.

**Independent Test**: Can be fully tested by sending a single GET request to a public test API (e.g., `https://api.example.com/posts`) and verifying the response appears in the terminal.

**Acceptance Scenarios**:

1. **Given** I have a `.http` file with a valid GET request, **When** I place my cursor on the request line and invoke the "Send Request" command, **Then** the request is sent and the response appears in the terminal panel within 2 seconds.
2. **Given** I have a `.http` file with multiple requests, **When** I place my cursor on one specific request and invoke the command, **Then** only the request under the cursor is sent to the API.
3. **Given** I invoke the "Send Request" command on a request, **When** the API returns a response, **Then** the terminal shows the complete response including status line, headers, and body.

---

### User Story 2 - Handle Request Errors Gracefully (Priority: P2)

As a developer, I want to see clear error messages when my HTTP request fails so that I can quickly diagnose and fix issues with my API calls.

**Why this priority**: Error handling is essential for a productive development experience. Without clear error messages, developers cannot effectively debug their API calls.

**Independent Test**: Can be tested by sending requests with invalid URLs, network failures, or server errors and verifying appropriate error messages appear in the terminal.

**Acceptance Scenarios**:

1. **Given** I attempt to send a request with an invalid URL format, **When** I invoke the command, **Then** the terminal displays a clear error message indicating the URL is invalid.
2. **Given** I attempt to send a request to a non-existent domain, **When** I invoke the command, **Then** the terminal displays a network connection error message.
3. **Given** I attempt to send a request to an API that returns a 4xx/5xx error, **When** I invoke the command, **Then** the terminal displays the actual HTTP response including the error status code and body.

---

### User Story 3 - Use Basic HTTP Methods and Headers (Priority: P3)

As a developer, I want to use common HTTP methods (GET, POST, PUT, DELETE, PATCH) and add custom headers to my requests so that I can test a variety of API endpoints.

**Why this priority**: Supporting common HTTP methods and headers enables testing of real-world APIs that require different request types and authentication headers.

**Independent Test**: Can be tested by creating requests with different methods and headers, then verifying they are sent correctly and the appropriate responses are received.

**Acceptance Scenarios**:

1. **Given** I have a POST request with a JSON body and Content-Type header, **When** I invoke the command, **Then** the request includes the specified body and headers, and the terminal shows the server's response.
2. **Given** I have a request with custom authentication headers, **When** I invoke the command, **Then** the request includes those headers and the server processes them correctly.
3. **Given** I use any of the supported HTTP methods (GET, POST, PUT, DELETE, PATCH), **When** I invoke the command, **Then** the request is sent with the correct method and the appropriate response is displayed.

---

### Edge Cases

- What happens when the `.http` file contains malformed HTTP requests (missing URL, invalid method)?
- What happens when the external HTTP execution tool (httpYac/kulala_cli) is not installed or not accessible?
- How does the system handle very large response bodies (e.g., >10MB)?
- What happens when the user invokes "Send Request" with the cursor not on a valid request line?
- How does the system handle concurrent requests if multiple requests are sent in quick succession?

## Requirements _(mandatory)_

### Functional Requirements

- **FR-001**: The system MUST recognize files with `.http` and `.rest` extensions as HTTP request files.
- **FR-002**: The system MUST provide basic syntax highlighting for HTTP methods, URLs, headers, and comment lines in `.http` files.
- **FR-003**: The system MUST provide a "Send Request" command accessible via the command palette.
- **FR-004**: When invoked with the cursor on a request line, the system MUST send only that specific request to the external HTTP execution tool.
- **FR-005**: The system MUST display the complete HTTP response (status line, headers, body) in the terminal panel within 2 seconds for simple GET requests.
- **FR-006**: The system MUST display clear, user-friendly error messages for invalid URLs, network failures, and other execution errors.
- **FR-007**: The system MUST support common HTTP methods: GET, POST, PUT, DELETE, PATCH.
- **FR-008**: The system MUST support custom headers in HTTP requests.
- **FR-009**: The system MUST delegate HTTP execution to an external tool (httpYac or kulala_cli) via a Zed task.
- **FR-010**: The system MUST identify the request block under the cursor regardless of comments or blank lines between requests.
- **FR-011**: The system MUST be developed using Test-Driven Development (Red-Green-Refactor). Every production code change (new features, bug fixes, and refactors) MUST be preceded by a failing test that specifies the intended behavior before the production code is written or modified.

### Key Entities

- **HTTP Request File**: A text file with `.http` or `.rest` extension containing one or more HTTP request definitions (method, URL, headers, body).
- **HTTP Request Block**: A single HTTP request definition consisting of a method line, optional headers, and optional body, separated by blank lines or comments.
- **HTTP Response**: The complete response from an API including the status line (e.g., `HTTP/1.1 200 OK`), all response headers, and the response body.
- **External Execution Tool**: An external CLI tool (httpYac or kulala_cli) that performs the actual HTTP request execution and returns results to the Zed extension.

## Success Criteria _(mandatory)_

### Measurable Outcomes

- **SC-001**: Developers can successfully send a simple GET request and view the complete response in under 3 seconds from command invocation.
- **SC-002**: 100% of HTTP requests sent from `.http` files produce visible output in the terminal panel (either success or error).
- **SC-003**: Error messages accurately describe the root cause of request failures 95% of the time.
- **SC-004**: The extension correctly identifies and sends the specific request under the cursor 100% of the time, regardless of file complexity.
- **SC-005**: Users can successfully execute requests using at least GET, POST, PUT, DELETE, and PATCH methods with custom headers.
- **SC-006**: 100% of production code changes are accompanied by a test written first (Red-Green-Refactor); CI MUST reject any PR that adds or modifies production code without a corresponding failing-first test.

## Assumptions

- The external HTTP execution tool (httpYac or kulala_cli) is already installed on the user's system and accessible in the PATH.
- Users have basic familiarity with HTTP request syntax and common HTTP methods.
- The `.http` files follow standard HTTP request format (method, URL, optional headers, optional body).
- Simple requests complete within 2 seconds under normal network conditions.
- The Zed terminal panel is available and can display output from external tasks.
- Users will primarily work with public or internal APIs that don't require complex authentication in Phase 1.
- Response bodies are text-based (JSON, XML, HTML, plain text) rather than binary content.
