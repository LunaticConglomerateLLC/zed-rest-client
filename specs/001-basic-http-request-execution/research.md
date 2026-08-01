# Research: Basic HTTP Request Execution

**Feature**: Basic HTTP Request Execution  
**Date**: 2026-07-27  
**Phase**: Phase 0 - Outline & Research

## Research Findings

### Zed Extension API

**Decision**: NEEDS CLARIFICATION - Zed extension API documentation not yet researched

**Rationale**: Initial research agents encountered context limitations when trying to research the Zed extension API. This is critical for understanding how to:

- Register commands in the command palette
- Access editor content and cursor position
- Execute external commands/tasks
- Display output in terminal panel
- Handle file type recognition

**Next Steps**: Need to research Zed extension API through:
- Official Zed documentation
- Example extensions in the Zed ecosystem
- Extension API reference for Rust

**Alternatives Considered**: None - this is required knowledge for implementation

---

### HTTP Client Libraries

**Decision**: **reqwest** (v0.13 with features: json, cookies, gzip)

**Rationale**: 
- **WASM Compatibility**: Native support for both native and WASM targets, essential for Zed extension compatibility
- **Feature-rich**: Built-in support for JSON, forms, cookies, compression, and proxies
- **Performance**: Built on hyper, excellent for concurrent requests
- **Ecosystem**: Most widely used Rust HTTP client with extensive community support
- **API Design**: Clean, intuitive API with comprehensive error handling
- **Maintainability**: Active development with regular updates

**Alternatives Considered**:
- **surf**: Good WASM support via `wasm-client` feature, but smaller ecosystem and less mature
- **ureq**: Minimal and simple, but no async support and no WASM compatibility
- **isahc**: Uses libcurl, mature but no WASM support and larger dependency footprint
- **hyper**: Highest performance but low-level, requires more code for basic operations

**Recommended Configuration**:
```toml
[dependencies]
reqwest = { version = "0.13", features = ["json", "cookies", "gzip"] }
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
```

**Integration Notes**: While this research identifies reqwest as the optimal choice for native Rust HTTP execution, the Phase 1 implementation will use external tool delegation (httpYac/kulala_cli) as specified in the feature requirements. The reqwest research informs the future native implementation roadmap.

---

### HTTP Request File Format

**Decision**: Standard HTTP request file format compatible with VSCode REST Client and IntelliJ HTTP Client

**Rationale**: This is the de facto standard for REST client HTTP files, providing:

- **Human-readable format**: Easy to write and understand
- **Broad compatibility**: Works with existing tools and editors
- **Feature completeness**: Supports all required HTTP methods, headers, and body types
- **Well-documented**: Extensive examples and community knowledge

**Format Specification**:

**File Extensions**: `.http`, `.rest`

**Request Block Structure**:
```
### Request Separator
# Comments
Method Request-URI HTTP-Version
Header-field: Header-value

Request-Body
```

**Supported Features**:
- HTTP methods: GET, POST, PUT, DELETE, PATCH, HEAD, OPTIONS, custom
- Custom headers: Any standard or custom header format
- Request bodies: JSON, XML, form data, multipart, file references
- Comments: Lines starting with `#` or `//`
- Request separators: Three or more consecutive `#` characters (`###`)
- Variables: `@variable` syntax for environment variables
- Request naming: `# @name requestName` syntax

**Parsing Algorithm**:
1. Split file into lines
2. Track parsing state: none → request line → headers → body
3. Identify request separators (`###`)
4. Skip comments and blank lines appropriately
5. Parse request line: method, URL, HTTP version
6. Parse headers: name-value pairs
7. Parse body: content after blank line following headers
8. Track line ranges for cursor-to-request mapping

**Cursor-to-Request Mapping**:
1. Parse all requests with their line ranges (start_line, end_line)
2. Find request containing cursor line
3. Fallback to nearest request if cursor not directly in a request
4. Handle edge cases: cursor on separators, comments, empty lines

**Edge Cases Identified**:
- Malformed requests: missing method, invalid URL, missing headers separator
- Multiple consecutive blank lines
- Comments in different sections
- Cursor on separator lines
- Very large response bodies (>10MB)
- Concurrent request execution

**Examples**:

**Simple GET Request**:
```http
GET https://api.example.com/users HTTP/1.1
```

**POST with JSON Body**:
```http
POST https://api.example.com/users HTTP/1.1
Content-Type: application/json

{
    "name": "John Doe",
    "email": "john@example.com"
}
```

**Multiple Requests**:
```http
@baseUrl = https://api.example.com

# Get all users
GET {{baseUrl}}/users HTTP/1.1

###

# Get specific user
GET {{baseUrl}}/users/123 HTTP/1.1

###

# Create user
POST {{baseUrl}}/users HTTP/1.1
Content-Type: application/json

{
    "name": "Jane Doe",
    "email": "jane@example.com"
}
```

**Alternatives Considered**: None - this is the established standard for HTTP request files

---

### External HTTP Execution Tools

**Decision**: **httpYac** for initial implementation

**Rationale**: 
- **VSCode Integration**: Originally developed for VSCode REST Client extension
- **Feature-complete**: Supports all HTTP methods, authentication, variables
- **Cross-platform**: Works on macOS, Linux, Windows
- **CLI interface**: Can be invoked from command line with file and line number
- **Output format**: Structured output that includes status, headers, and body

**Alternatives Considered**:
- **kulala_cli**: Also viable, but httpYac has better documentation and VSCode integration experience

**Installation** (httpYac):
```bash
# via npm
npm install -g httpyac

# via homebrew (macOS)
brew install httpyac

# via cargo
cargo install httpyac
```

**Command Line Usage**:
```bash
# Execute request at specific line in file
httpyac test.http --line 10

# Execute with output formatting
httpyac test.http --line 10 --output pretty

# Execute specific request by name
httpyac test.http --name "getUser"
```

**Output Format**: httpYac provides structured output including:
- HTTP status line
- Response headers
- Response body
- Execution time
- Error messages

**Integration Notes**: 
- Will invoke httpYac as external command from Zed extension
- Parse structured output for display in Zed terminal
- Handle httpYac not installed scenario gracefully

---

### Additional Technical Decisions

#### Async Runtime

**Decision**: **Tokio** (v1.x with rt-multi-thread and macros features)

**Rationale**:
- Industry standard for Rust async programming
- Required by reqwest for async HTTP operations
- Multi-threaded runtime provides better performance for concurrent requests
- Macros simplify async code

**Configuration**:
```toml
[dependencies]
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

#### Error Handling

**Decision**: **anyhow** for application-level errors, **thiserror** for library errors

**Rationale**:
- **anyhow**: Provides convenient error context, excellent for application code
- **thiserror**: Enables proper error types for library APIs, better for public interfaces
- Both integrate well with Rust's error handling ecosystem

**Configuration**:
```toml
[dependencies]
anyhow = "1.0"
thiserror = "1.0"
```

#### Serialization

**Decision**: **serde** (v1.0) with **serde_json** (v1.0)

**Rationale**:
- De facto standard for Rust serialization
- Required by reqwest for JSON handling
- Excellent performance and ecosystem support

**Configuration**:
```toml
[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
```

---

### Unresolved Research Items

The following items still need clarification and should be researched before implementation:

1. **Zed Extension API**: Critical missing piece - need to understand:
   - Extension lifecycle and initialization
   - Command registration and handling
   - Editor API for file content and cursor position access
   - Task execution for external commands
   - Terminal output display
   - File type and language configuration

2. **External Tool Invocation**: Need to clarify:
   - How to invoke external commands from Zed extension
   - How to capture and parse external command output
   - How to display output in Zed terminal panel
   - Error handling when external tools are not installed

3. **Testing Framework**: Need to determine:
   - Testing approach for Zed extensions
   - How to test extension commands
   - How to mock external tool execution
   - Integration testing requirements

---

## Implementation Roadmap

### Phase 1 (Current): External Tool Delegation
- Use httpYac for HTTP execution
- Focus on basic request parsing and execution
- Terminal output display
- Error handling

### Phase 2 (Future): Native Rust Execution
- Replace httpYac with reqwest-based native implementation
- Improve performance and reliability
- Reduce external dependencies
- Better error messages and debugging

### Phase 3 (Future): Advanced Features
- OpenAPI spec validation
- Variable substitution and environment support
- Authentication helpers
- Response formatting and syntax highlighting
- Request history and replay

---

## Architecture Decisions

### Request Parser
- **Language**: Rust
- **Approach**: Line-by-line parsing with state machine
- **Output**: Structured request objects with line ranges

### External Tool Integration
- **Tool**: httpYac (initially)
- **Invocation**: External command execution via Zed task API
- **Output Parsing**: Structured response parsing for terminal display

### Response Display
- **Location**: Zed terminal panel
- **Format**: Complete HTTP response (status line, headers, body)
- **Formatting**: Pretty-print JSON when possible

### Error Handling
- **Strategy**: Graceful degradation with clear error messages
- **Scenarios**: 
  - Invalid HTTP request format
  - External tool not installed
  - Network failures
  - Server errors (4xx, 5xx)

---

## Next Steps

1. **Research Zed Extension API** (BLOCKING)
   - Official documentation
   - Example extensions
   - API reference

2. **Create Phase 1 Design Artifacts**
   - `data-model.md`: Entity definitions
   - `contracts/`: Interface specifications
   - `quickstart.md`: Validation scenarios

3. **Generate Implementation Tasks**
   - Create `tasks.md` with actionable implementation steps
   - Include dependencies and ordering
   - Define testing strategy

---

**Research Status**: Phase 0 research complete except for Zed Extension API documentation, which is blocking for detailed implementation planning.
