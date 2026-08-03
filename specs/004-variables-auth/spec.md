# Feature Specification: Variables System & Core Authentication

**Feature Branch**: `004-variables-auth`

**Created**: 2026-08-02

**Status**: Draft

**Input**: User description: "Variables System & Core Authentication — a variables engine for dynamic request composition (environment variables, system dynamic variables, response variables) plus native Basic Authentication and Bearer Token schemes, building on the native HTTP engine."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Manage Environments & Switch Between Them (Priority: P1)

As a developer, I want to define environment variables (key-value pairs) in a dedicated file at the workspace root and switch between named environments (e.g., `development`, `staging`, `production`) via the command palette or a status-bar picker so that I can test the same requests against multiple server configurations without editing the request manually.

**Why this priority**: Environment management is the foundation of the entire variables system. Every other capability (dynamic variables, response variables, authentication) ultimately resolves values that come — in whole or in part — from the active environment. Without it, variables have no backing store, making this the highest-value, highest-leverage story.

**Independent Test**: Can be fully tested by creating an environment file with two named environments, running the "Set Environment" command to switch between them, and verifying the active environment name updates in the status bar and that requests resolve using the newly active values.

**Acceptance Scenarios**:

1. **Given** an environment file at the workspace root contains `{"dev": {"base_url": "http://localhost:3000"}, "prod": {"base_url": "https://api.example.com"}}`, **When** the user runs "Set Environment" and selects `dev`, **Then** the status bar shows `dev` and a request `GET {{base_url}}/users` is sent to `http://localhost:3000/users`.
2. **Given** the active environment is `dev`, **When** the user switches to `prod`, **Then** all subsequent requests resolve `{{base_url}}` to `https://api.example.com` immediately, with no restart or file reload required.
3. **Given** an environment file contains values that look sensitive (e.g., API keys), **When** the user views logs at any level, **Then** the raw values never appear in output; only redacted placeholders (e.g., `{{api_key}} => "***"`) are shown.
4. **Given** an environment is referenced by a request but is undefined, **When** the user runs the request, **Then** execution is blocked with a clear error naming the missing variable.

---

### User Story 2 - Resolve Variables Everywhere via `{{variable}}` (Priority: P1)

As a developer, I want to embed `{{variable_name}}` placeholders in the request line, headers, and body of my `.http` files and have them resolved automatically before the request is sent so that requests are reusable across contexts. Undefined variables must be flagged in the editor and block execution.

**Why this priority**: Placeholder resolution is the primary interaction surface of the variables system and is required to make environments (Story 1) and response variables (Story 4) useful. Together with Story 1 it forms the visible MVP: define variables, switch environments, watch requests adapt.

**Independent Test**: Can be tested by writing an `.http` file that uses `{{var}}` in the URL, a header, and the body, executing it against a local test server, and verifying all three locations are correctly interpolated. A second test with `{{undefined_var}}` verifies the squiggle diagnostic and blocked execution.

**Acceptance Scenarios**:

1. **Given** an `.http` file contains `GET {{base_url}}/users` with `base_url` defined in the active environment, **When** the request runs, **Then** the request is dispatched to the resolved URL.
2. **Given** an `.http` file contains a header line `X-Request-Id: {{request_id}}` and a JSON body `{"tenant": "{{tenant}}"}` with both variables defined, **When** the request runs, **Then** the sent request contains the interpolated values in both the header and the body.
3. **Given** a variable resolves to another variable's name (nested placeholder), **When** the request runs, **Then** resolution continues recursively until placeholders are fully resolved or a cycle is detected (cycle reported as an error).
4. **Given** an `.http` file contains `{{undefined_var}}`, **When** the file is open and the request is executed, **Then** a diagnostic squiggle appears under the placeholder and execution is blocked with a clear error message. Hovering the placeholder reveals: "Variable 'undefined_var' is not defined in current environment."

---

### User Story 3 - Generate Dynamic Values with System Variables (Priority: P2)

As a developer, I want built-in system dynamic variables that generate fresh values at request time — random UUIDs, timestamps, formatted datetimes, random integers, process environment values, and `.env` file values — so that I can make every request unique and read configuration from the host system.

**Why this priority**: System variables deliver immediate value for idempotency testing and request uniqueness with zero user setup, building directly on the resolution engine from Story 2. They do not depend on Story 4, so they can ship independently.

**Independent Test**: Can be tested by executing requests containing each of the six dynamic variables against a test server and asserting the generated values match their expected formats (UUID v4 regex, valid epoch, ISO-8601, integer within range, actual process value, `.env` contents).

**Acceptance Scenarios**:

1. **Given** a request contains `{{$guid}}`, **When** the request executes, **Then** the generated value matches the UUID v4 format and a second execution produces a different value.
2. **Given** a request contains `{{$timestamp}}`, **When** the request executes, **Then** the value is the current Unix epoch in seconds within ±5s of the execution time.
3. **Given** a request contains `{{$datetime}}` or `{{$datetime "dd/MM/yyyy"}}`, **When** the request executes, **Then** the value is the current ISO-8601 datetime, honoring a user-supplied format when provided.
4. **Given** a request contains `{{$randomInt 1 100}}`, **When** the request executes, **Then** the value is an integer in the inclusive range [1, 100].
5. **Given** a request contains `{{$processEnv PATH}}`, **When** the request executes, **Then** the value is the `PATH` value from the extension's process environment.
6. **Given** a `.env` file exists in the workspace root with `SECRET_TOKEN=abc` and a request contains `{{$dotenv SECRET_TOKEN}}`, **When** the request executes, **Then** the value resolves to `abc`.

---

### User Story 4 - Capture & Reuse Response Variables (Priority: P2)

As a developer, I want to capture data from a previous response using `@variable = response.body.path` lines in my `.http` file and reference those as `{{variable}}` in subsequent requests within the same file so that I can chain requests (e.g., login then authorized call) without copying values manually.

**Why this priority**: Response chaining is a high-value workflow, especially combined with authentication (Story 5), but it depends on the resolution engine (Story 2) and introduces per-file session state, making it a natural second slice after Stories 1–2 are stable.

**Independent Test**: Can be tested by placing a login request followed by `@token = response.body.token` and a second request using `Authorization: Bearer {{token}}` in the same file, executing the login, then executing the second request, and verifying the token value is injected. The test server can assert the received header.

**Acceptance Scenarios**:

1. **Given** a `POST /login` request that returns `{"token": "abc123"}` followed by the line `@token = response.body.token` and a request `GET /profile` with `Authorization: Bearer {{token}}`, **When** the login is executed first and then the profile request, **Then** `{{token}}` resolves to `abc123`.
2. **Given** a response variable line references a path that does not exist in the response body, **When** the dependent request executes, **Then** resolution fails with a clear error identifying the missing field path.
3. **Given** response variables are captured in a file, **When** the user closes the file or triggers a "Clear Variables" action, **Then** all captured variables for that file are discarded.
4. **Given** a request references a response variable defined later in the file, **When** that request is executed first, **Then** execution is blocked with a clear "variable not yet available" style error.

---

### User Story 5 - Authenticate with Basic & Bearer Natively (Priority: P2)

As a developer, I want to set authentication on requests natively — Basic (username:password base64-encoded) or Bearer Token — expressed either through standard header syntax with variables or through a dedicated `@auth` syntax, so that I can hit protected endpoints without manually encoding credentials.

**Why this priority**: Authentication is a top use case for any REST client and pairs naturally with response variables (capture token from login). However, header-based auth works even without dedicated syntax (users can hand-write headers), so this story enhances rather than underlies the others, placing it at P2.

**Independent Test**: Can be tested by executing a request with Basic auth (credentials via variables) against a test server that echoes the `Authorization` header, and asserting it matches the expected base64-encoded `username:password`. Bearer works analogously.

**Acceptance Scenarios**:

1. **Given** an `.http` file with variables `username=admin`, `password=s3cret` and a request with `Authorization: Basic {{username}}:{{password}}`, **When** the request executes, **Then** the sent `Authorization` header equals `Basic YWRtaW46czNjcmV0` (base64 of `admin:s3cret`).
2. **Given** a request with the dedicated syntax `@auth basic` plus a variables reference to a username/password pair, **When** the request executes, **Then** the equivalent `Authorization: Basic ...` header is produced without the user writing the header manually.
3. **Given** a request with the dedicated syntax `@auth bearer <token-or-variable>`, **When** the request executes, **Then** the sent header is `Authorization: Bearer <resolved-token>`.
4. **Given** auth credentials reference variables that are undefined, **When** the request executes, **Then** execution is blocked with a clear error message.

---

### Edge Cases

- What happens when a variable placeholder appears in a part of the request that is not resolved (e.g., inside a quoted string in the body)? It is resolved everywhere the same way, and unresolved placeholders are flagged rather than silently sent.
- How does the system handle a variable whose value contains another placeholder (nested resolution)? Resolution is recursive with cycle detection; a cycle produces an error instead of an infinite loop.
- What happens when the environment file is missing, malformed (invalid JSON), or references itself? A missing file is ignored (fallback to process environment only), malformed content produces a clear user error.
- What happens when the same variable name is defined in multiple scopes? Resolution order defines precedence: request-scoped (response) variables win, then system dynamic variables, then active environment + `.env`, then process environment.
- How are secrets handled if the user commits an environment file with a real key? The extension never logs raw values and ships `.gitignore` guidance; encrypted storage and git-leak protection are out of scope for this feature.
- What happens when a response is not JSON when a `response.body.path` references it? Extraction returns a clear "not a valid JSON value at path" error; XML extraction is deferred to a later phase.
- What happens when users type `{{` and no completion appears? Autocompletion is out of scope; only on-execution diagnostics are provided in this release.
- What happens if a dynamic variable is invoked with the wrong argument count (e.g., `{{$randomInt}}` with no bounds)? A clear usage error is shown.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST read environment definitions from an environment file at the workspace root and support at least one of JSON, YAML, or `.env` formats.
- **FR-002**: System MUST provide a "Set Environment" command that lists all named environments and activates the selected one; the active environment MUST be persisted across editor sessions and shown in the status bar.
- **FR-003**: System MUST allow a user-definable "No Environment" mode where only system variables, `.env`, and process environment values are available.
- **FR-004**: System MUST resolve `{{variable}}` placeholders in request lines, headers, and bodies before a request is sent, using recursive resolution with cycle detection.
- **FR-005**: System MUST flag undefined variables with an in-editor diagnostic (squiggle) and block request execution with a clear error message.
- **FR-006**: System MUST support the dynamic variables `$guid`, `$timestamp`, `$datetime` (with optional format), `$randomInt min max`, `$processEnv NAME`, and `$dotenv NAME`, all generated at execution time.
- **FR-007**: System MUST support request-scoped response variables declared via `@name = response.body.path`, scoped to a single file, capturing values from the most recent execution of the request they follow, and persisting until the file is closed or explicitly cleared.
- **FR-008**: System MUST support Basic authentication (base64-encoded `username:password`) and Bearer Token authentication, both via inline header syntax with variables and via a dedicated `@auth` syntax.
- **FR-009**: System MUST include a ruleset that prevents environment values from being logged in raw form; debug logs MUST show redacted placeholders.
- **FR-010**: System MUST return a detailed resolution report per execution identifying which variables resolved successfully and which failed, including the failure reason.
- **FR-011**: The resolution order for any variable lookup MUST be fixed: (1) request-scoped response variables, (2) system dynamic variables, (3) active environment followed by workspace `.env` file, (4) process environment as final fallback.
- **FR-012**: Response variable extraction MUST support JSON response bodies in this release; `@name = response.body.path` with a missing path MUST produce a clear error.

### Key Entities

- **Environment**: A named set of key-value variable definitions (e.g., `dev`, `staging`, `prod`) stored in the environment file. Zero or more environments exist; the active environment determines resolution precedence.
- **Environment Variable**: A key-value pair belonging to an environment; relied upon by placeholder resolution and referenced by name.
- **Dynamic Variable**: A system-provided, request-time generator (`$guid`, `$timestamp`, `$datetime`, `$randomInt`, `$processEnv`, `$dotenv`) with no storage or configuration.
- **Response Variable**: A file-scoped variable defined by `@name = response.body.path`, capturing a value from a prior response and available to subsequent requests in the same file.
- **Resolution Report**: The per-execution outcome of variable lookup, listing resolved variables, their (redacted) sources, and any failures with reasons.
- **Authentication Scheme**: The declared authorization mode of a request — Basic, Bearer Token, or None — with its associated credentials, expressed via headers or dedicated syntax.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of requests using only defined variables execute with fully resolved URLs, headers, and bodies, with zero unresolved placeholders remaining.
- **SC-002**: Switching environments updates every variable-dependent value in subsequent requests with no editor restart and no manual file edits.
- **SC-003**: 100% of requests containing an undefined variable are blocked from execution and show an in-editor diagnostic referencing the exact variable name.
- **SC-004**: Each of the six dynamic variable types produces format-correct values in 100% of executions, as verified by automated tests.
- **SC-005**: A response variable captured from a JSON body resolves correctly in a subsequent request in the same file in 100% of supported (matching schema, JSON body) cases.
- **SC-006**: Basic and Bearer authentication produce standards-correct `Authorization` headers in 100% of executions with supplied credentials.
- **SC-007**: Audit of debug logs shows 0 occurrences of raw environment variable values; all variable references appear redacted.
- **SC-008**: Variable resolver and response-variable extraction maintain ≥90% test coverage per the constitution's 90% Rule, including tests for nesting, error handling, and each dynamic variable type.

## Assumptions

- Users write `.http` files for one primary API target at a time and switch environments when testing multiple targets; environment switching is explicit rather than automatic.
- The default environment file name follows the VSCode REST Client convention (`environments.json` or `http-client.env.json`), with `.env` as an additional supported source at the workspace root; at least one of these formats is supported in this release.
- Environment values are plaintext on disk; users are guided via `.gitignore` and documentation, with encrypted storage and git-leak protection deferred (per the feature's out-of-scope list).
- Variable syntax is `{{variable_name}}` with the syntax `{{$dynamic args}}` for system variables and `@name = response.body.path` for response variables.
- Response variables are scoped per-file and live only for the editor session; they are not persisted to disk and not shared across files.
- JSON response extraction (`response.body.path`) is required in this release; XML extraction, file variables (`{{$file}}`), autocompletion, and advanced auth schemes (Digest, OAuth2, AWS SigV4, etc.) are explicitly out of scope.
- Debug-only logging is acceptable for resolution tracing under the redaction rule; production logging never outputs variable values in any form.
- This feature builds on the native HTTP engine and `.http` parser from Features 001–003; no changes to those subsystems are required beyond consuming them.

## Technical Constraints & Data Structures

The following structures and ordering are mandated for the implementation planning phase; they are recorded here as signed decisions from the feature author.

**Parsing order for request execution**:

1. Parse `.http` request blocks.
2. Parse `@name = value` lines that precede a request as request-scoped variable declarations for that file.
3. Parse `@auth <scheme> <args>` directives.
4. Apply variable resolution during request assembly (URL → headers → body), in the fixed lookup order: (1) request-scoped variables, (2) dynamic system variables, (3) active environment + `.env`, (4) process environment.
5. Register `response.body.path` captures from response after execution.

**Core data structures**:

- **`VariableResolver`**: Resolves placeholders in a string recursively with depth/cycle detection; owns the lookup-order precedence (request scope → dynamic → environment → process env); produces a `ResolutionReport` with redacted sources and per-variable outcomes.
- **`EnvironmentManager`**: Loads the environment file(s); retains all named environments; tracks the active environment name; persists the active selection; supplies environment key-value lookups; parses `.env` as a secondary source.
- **`ResponseVariableStore`**: Per-file (`file URI` keyed) map of `@name` — captured-value pairs; inserts values from JSON response extraction after execution; clears on file close or explicit "Clear Variables"; consulted by the resolver as the highest-precedence scope.

## Prioritized Implementation Tasks (8 tasks)

1. **T1 — Environment file parsing & environment switching** (Stories 1): read JSON env file, enumerate environments, "Set Environment" command, status-bar indicator, persistence of active environment.
2. **T2 — `VariableResolver` core with fixed lookup order** (Stories 1, 2): placeholder scanning, recursive resolution, cycle detection, precedence chain, `ResolutionReport`.
3. **T3 — Undefined-variable diagnostics & execution blocking** (Story 2): in-editor squiggle via diagnostics API + block-on-execution error surfaced through the resolution report.
4. **T4 — Dynamic system variables** (Story 3): `$guid`, `$timestamp`, `$datetime` (formatted), `$randomInt`, `$processEnv`, `$dotenv` as resolver-provided generators, with unit tests per type.
5. **T5 — `@name = response.body.path` parsing & JSON extraction** (Story 4): extend parser for `@` declaration lines; register into `ResponseVariableStore`, per-file lifetime.
6. **T6 — Response-variable capture & reuse plus store lifecycle** (Story 4): capture `response.body.path` from JSON bodies, inject into subsequent same-file requests, clear-on-close/clear command.
7. **T7 — Native Basic & Bearer authentication** (Story 5): `@auth` syntax parsing, Basic base64 encoding, Bearer header construction, variable-driven credentials.
8. **T8 — Security hardening, debug redaction & docs** (All stories): redaction rules for all logs, `.gitignore` guidance, USAGE.md/README.md/ARCHITECTURE.md/CHANGELOG.md updates per Living Documentation policy.

## Constitution Alignment

| Principle | How This Feature Aligns |
|:---|:---|
| **Native Zed Integration** | Variables and auth are implemented in Rust directly in the extension — no CLI delegation; auth integrates with the native `reqwest` engine from Feature 3. |
| **Zero-Compromise Quality** | Full error handling for undefined variables, malformed env files, extraction failures; comprehensive unit tests for every resolver path (90% Rule). |
| **Test-Driven Development Mandate** | Every task ships with a failing-first test (Red-Green-Refactor); resolver, generators, extraction, and auth all have dedicated test suites. |
| **Security** | Never log raw credential or environment values; the redaction rule is enforced at the logging boundary and audited by tests. |
| **Living Documentation** | README.md, USAGE.md, ARCHITECTURE.md, and CHANGELOG.md are updated as part of the feature (T8). |
| **Spec-First Execution** | Environment switching and variable resolution stay consistent with the existing OpenAPI-driven request validation. |

## Data Structures — Behavior Contracts

- **`VariableResolver`**:
  - **Inputs**: A string (URL, header value, or body) containing `{{...}}` placeholders; a lookup scope stack built per request execution (file-scoped response store, environment manager, process environment).
  - **Output**: Reports resolved/failed variables for the executor to surface; fails (blocking) when any referenced variable is undefined.

- **`EnvironmentManager`**:
  - **Inputs**: Environment file path(s) at workspace root; active-environment query from the resolver; "Set Environment" selection.
  - **Outputs**: Key-value lookup for the active environment; `.env` key-value lookup; active-environment name for status bar.

- **`ResponseVariableStore`**:
  - **Inputs**: `@name = response.body.path` declarations per file; parsed JSON response bodies; file-close and "Clear Env/Values" events.
  - **Outputs**: Per-file `HashMap` of resolved name→value; consulted at highest precedence by `VariableResolver`.
