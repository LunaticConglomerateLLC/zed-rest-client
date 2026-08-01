# Data Model: Basic HTTP Request Execution

**Feature**: Basic HTTP Request Execution  
**Date**: 2026-07-27  
**Phase**: Phase 1 - Design & Contracts

## Core Entities

### 1. HttpRequest

Represents a parsed HTTP request block from a `.http` or `.rest` file.

**Fields**:
- `method: HttpMethod` - HTTP method (GET, POST, PUT, DELETE, PATCH, etc.)
- `url: String` - Complete request URL or path
- `http_version: String` - HTTP version (default: "HTTP/1.1")
- `headers: HashMap<String, String>` - Request headers
- `body: Option<String>` - Request body content
- `line_range: (usize, usize)` - Start and end line numbers in the source file
- `name: Option<String>` - Optional request name from `@name` annotation
- `variables: HashMap<String, String>` - Variables defined in the request block

**Validation Rules**:
- `method` must be a valid HTTP method
- `url` must be a valid URL or path
- `headers` must follow `FieldName: FieldValue` format
- `body` must be present for POST, PUT, PATCH methods
- Line range must be valid (start <= end)

**State Transitions**: N/A (immutable after parsing)

---

### 2. HttpResponse

Represents the HTTP response received from an executed request.

**Fields**:
- `status_code: u16` - HTTP status code (e.g., 200, 404, 500)
- `status_text: String` - HTTP status text (e.g., "OK", "Not Found")
- `headers: HashMap<String, String>` - Response headers
- `body: String` - Response body content
- `execution_time_ms: u64` - Request execution time in milliseconds
- `request_id: String` - Unique identifier for the request

**Validation Rules**:
- `status_code` must be between 100 and 599
- `execution_time_ms` must be positive
- `request_id` must be unique per session

**State Transitions**: N/A (immutable after receipt)

---

### 3. HttpMethod

Enumeration of supported HTTP methods.

**Variants**:
- `GET`
- `POST`
- `PUT`
- `DELETE`
- `PATCH`
- `HEAD`
- `OPTIONS`
- `Custom(String)` - For non-standard methods

**Validation Rules**:
- Must match standard HTTP method names
- Custom methods must be uppercase alphanumeric strings

**State Transitions**: N/A (enumeration is immutable)

---

### 4. RequestParseError

Represents errors that can occur during HTTP request parsing.

**Variants**:
- `InvalidMethod(String)` - Invalid HTTP method syntax
- `InvalidUrl(String)` - Invalid URL format
- `InvalidHeader(String)` - Invalid header format
- `MissingBody(String)` - Missing required request body
- `InvalidSyntax(String)` - General syntax error
- `CursorNotOnRequest(usize)` - Cursor position not on a valid request

**Validation Rules**:
- Must include line number where error occurred
- Must provide descriptive error message

**State Transitions**: N/A (error type is immutable)

---

### 5. ExecutionError

Represents errors that can occur during HTTP request execution.

**Variants**:
- `ToolNotInstalled(String)` - External HTTP tool not installed
- `ToolExecutionFailed(String)` - External tool execution failed
- `NetworkError(String)` - Network connection error
- `TimeoutError(u64)` - Request timed out after specified milliseconds
- `InvalidResponseFormat(String)` - Could not parse tool output
- `AuthorizationError(String)` - Authentication/authorization failed

**Validation Rules**:
- Must include context about what failed
- Must provide user-friendly error message

**State Transitions**: N/A (error type is immutable)

---

### 6. RequestExecution

Represents the context and state of a single request execution.

**Fields**:
- `request: HttpRequest` - The request being executed
- `response: Option<HttpResponse>` - Response if execution completed
- `error: Option<ExecutionError>` - Error if execution failed
- `status: ExecutionStatus` - Current execution status
- `start_time: Option<DateTime<Utc>>` - Execution start time
- `end_time: Option<DateTime<Utc>>` - Execution end time

**Validation Rules**:
- Must have either `response` or `error` (not both)
- `end_time` must be after `start_time` if both present

**State Transitions**:
```
Pending → InProgress → Completed (with response)
Pending → InProgress → Failed (with error)
```

---

### 7. ExecutionStatus

Enumeration of possible execution states.

**Variants**:
- `Pending` - Request queued for execution
- `InProgress` - Request currently executing
- `Completed` - Request completed successfully
- `Failed` - Request execution failed
- `Cancelled` - Request cancelled by user

**Validation Rules**: N/A (enumeration is immutable)

**State Transitions**: Linear progression, no reversions allowed

---

## Support Types

### 8. CursorPosition

Represents the cursor position in the editor.

**Fields**:
- `line: usize` - Line number (0-indexed)
- `column: usize` - Column number (0-indexed)

**Validation Rules**:
- Both values must be non-negative
- Must be within file bounds

---

### 9. FileContext

Represents the context of the file being edited.

**Fields**:
- `path: String` - Absolute path to the file
- `content: String` - Complete file content
- `language: String` - File language/extension (http, rest, etc.)
- `requests: Vec<HttpRequest>` - All parsed requests in the file

**Validation Rules**:
- `path` must be a valid file path
- `language` must be a supported file type
- `requests` must be ordered by line number

---

### 10. TerminalOutput

Represents formatted output for terminal display.

**Fields**:
- `content: String` - Formatted output content
- `output_type: OutputType` - Type of output (success, error, info)
- `timestamp: DateTime<Utc>` - When output was generated

**Validation Rules**:
- `content` must be properly formatted for terminal display
- `timestamp` must be current time

---

### 11. OutputType

Enumeration of terminal output types for formatting.

**Variants**:
- `Success` - Successful request execution
- `Error` - Error message
- `Info` - Informational message
- `Warning` - Warning message

**Validation Rules**: N/A (enumeration is immutable)

---

## Entity Relationships

### Primary Relationships

```
FileContext (1) ────── (*) HttpRequest
HttpRequest (1) ──────── (1) RequestExecution  
RequestExecution (1) ──── (?) HttpResponse
RequestExecution (1) ──── (?) ExecutionError
HttpRequest (*) ──────── (?) HttpMethod
```

### Key Relationships Explained

1. **FileContext → HttpRequest**: One file contains multiple requests
2. **HttpRequest → RequestExecution**: One request can have multiple executions (history)
3. **RequestExecution → HttpResponse/ExecutionError**: Mutually exclusive success/error states
4. **HttpRequest → HttpMethod**: Many requests can use the same method type

---

## Data Flow

### Request Execution Flow

```mermaid
graph TD
    A[Cursor Position] --> B[Find Request]
    B --> C[Parse HttpRequest]
    C --> D[Create RequestExecution]
    D --> E[Invoke External Tool]
    E --> F{Success?}
    F -->|Yes| G[Parse HttpResponse]
    F -->|No| H[Create ExecutionError]
    G --> I[Update RequestExecution]
    H --> I
    I --> J[Format TerminalOutput]
    J --> K[Display in Terminal]
```

---

## Storage Strategy

### In-Memory Storage
- **HttpRequest**: Cached in FileContext during editing session
- **RequestExecution**: Stored in execution history during session
- **HttpResponse**: Stored in completed RequestExecution objects

### Persistence
- **No persistence required** for Phase 1
- Future phases may implement request history persistence

---

## Performance Considerations

### Parsing Performance
- **Lazy parsing**: Parse requests only when needed (cursor movement, command invocation)
- **Incremental parsing**: Re-parse only affected regions when file changes
- **Caching**: Cache parsed requests until file is modified

### Execution Performance  
- **Concurrent requests**: Support multiple simultaneous request executions
- **Timeout handling**: Default 30-second timeout per request
- **Response size limiting**: Handle responses up to 10MB efficiently

---

## Security Considerations

### Input Validation
- **URL validation**: Prevent malicious URL schemes (file://, javascript://)
- **Header sanitization**: Remove potentially dangerous headers
- **Body size limits**: Prevent excessive memory usage

### Execution Safety
- **Tool validation**: Verify external tool installation before execution
- **Command escaping**: Properly escape file paths and arguments
- **Resource limits**: Enforce timeout and size limits

---

## Extension Points

### Phase 2 Extensions
- **Request variables**: Add variable substitution support
- **Authentication**: Add authentication helpers (Bearer tokens, basic auth)
- **Response formatting**: Add JSON pretty-printing, syntax highlighting
- **Request history**: Add history tracking and replay functionality

### Phase 3 Extensions
- **OpenAPI validation**: Add schema validation against OpenAPI specs
- **Environment support**: Add environment-specific configurations
- **Test assertions**: Add response validation and test assertions
- **Collection support**: Add request collections and organization

---

## Summary

This data model provides a comprehensive foundation for the Basic HTTP Request Execution feature:

- **7 core entities** covering requests, responses, errors, and execution state
- **4 support types** for cursor management, file context, and terminal output
- **Clear state transitions** for request execution lifecycle
- **Well-defined relationships** between entities
- **Performance optimizations** for parsing and execution
- **Security considerations** for safe request execution
- **Clear extension points** for future enhancements

The model balances simplicity for Phase 1 implementation while providing structure for future feature expansion.
