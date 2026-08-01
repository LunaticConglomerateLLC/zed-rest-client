# Tasks: Basic HTTP Request Execution

**Input**: Design documents from `/specs/001-basic-http-request-execution/`

**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/

**Tests**: Test tasks are MANDATORY and follow a Test-First (Red-Green-Refactor) discipline. The spec requires TDD via **FR-011**, the success criteria enforce it via **SC-006** (100% of production code changes accompanied by a failing-first test; CI rejects non-compliant PRs), and the constitution (`.specify/memory/constitution.md`) mandates the Red-Green-Refactor cycle for all production code. Every implementation task below is paired with a preceding RED test task that MUST be written and observed to FAIL before the production code is written. Non-production artifacts (formatting configs, syntax highlight queries, extension manifests, documentation) are exempt from test-first ordering.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions
- **RED 🔴**: Test-first task — write the test, run it, confirm it FAILS before the paired implementation task
- **GREEN 🟢**: Implementation task — make the paired RED test pass (and only that behavior)

## Path Conventions

- **Zed extension (single project)**: `src/`, `tests/`, `languages/`, `docs/` at repository root
- Paths follow the structure defined in `plan.md`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure for the Zed extension

> Setup tasks produce non-production artifacts (Cargo config, manifests, language configs, tooling). Per the constitution TDD mandate, these are EXEMPT from test-first ordering.

- [x] T001 Initialize Cargo project with dependencies in Cargo.toml — NOTE: reqwest/tokio deferred to the native-execution phase per research.md (external-tool delegation in Phase 1); included serde, serde_json, anyhow, thiserror, zed_extension_api. Crate type is cdylib for WASM.
- [x] T002 [P] Create Zed extension manifest (id, name, version) in extension.toml
- [x] T003 [P] Configure `.http`/`.rest` file type recognition in languages/http.toml
- [x] T004 [P] Configure basic syntax highlighting for HTTP methods, URLs, headers, comments in languages/http/highlights.scm — NOTE: requires a tree-sitter `http` grammar to activate; grammar wiring deferred.
- [x] T005 [P] Configure rustfmt (rustfmt.toml) and clippy (.clippy.toml) per constitution code style rules

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core data structures, parser, and extension skeleton that MUST be complete before any user story can be implemented

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

> Foundational types and the parser are production code. Per FR-011, each must be preceded by a failing test. Tests for the foundational parser are placed in this phase (RED) before their implementation (GREEN).

- [x] T006 [P] 🔴 RED: Unit tests for `HttpMethod` parsing/variants and `CursorPosition` validation in tests/unit/request_parser_test.rs
- [x] T007 [P] 🔴 RED: Unit tests for `HttpRequest` and `FileContext` construction and validation in tests/unit/request_parser_test.rs
- [x] T008 [P] 🔴 RED: Unit tests for `RequestParseError` and `ExecutionError` variant construction in tests/unit/error_handler_test.rs
- [x] T009 [P] 🔴 RED: Unit tests for `HttpResponse`, `TerminalOutput`, `OutputType`, `ExecutionStatus` construction in tests/unit/response_formatter_test.rs
- [x] T010 🟢 GREEN: Define `HttpMethod` and `CursorPosition` types in src/request_parser.rs (make T006 pass)
- [x] T011 🟢 GREEN: Define `HttpRequest` and `FileContext` types in src/request_parser.rs (make T007 pass)
- [x] T012 🟢 GREEN: Define `RequestParseError` and `ExecutionError` enums in src/error_handler.rs (make T008 pass)
- [x] T013 🟢 GREEN: Define `HttpResponse`, `TerminalOutput`, `OutputType`, `ExecutionStatus` types in src/response_formatter.rs (make T009 pass)
- [x] T016 🔴 RED: Unit tests for extension entry point command registration skeleton in tests/unit/main_test.rs
- [x] T014 🔴 RED: Unit tests for request block parser — separator detection (`###`) and cursor-to-request mapping in tests/unit/request_parser_test.rs
- [x] T015 🟢 GREEN: Implement request block parser with separator detection and cursor-to-request mapping in src/request_parser.rs (make T014 pass; depends on T010, T011)
- [x] T017 🟢 GREEN: Create extension entry point and "Send Request" command registration skeleton in src/main.rs (make T016 pass)

**Checkpoint**: Foundation ready - user story implementation can now begin in parallel

---

## Phase 3: User Story 1 - Execute Simple GET Request (Priority: P1) 🎯 MVP

**Goal**: Send a simple HTTP GET request from a `.http` file by placing the cursor on a request line and invoking the "Send Request" command; response appears in the terminal panel.

**Independent Test**: Send a single GET request to a public test API (e.g., `https://api.example.com/posts`) from a `.http` file and verify the complete response (status line, headers, body) appears in the terminal within 2 seconds.

### RED Tests for User Story 1 (write first, confirm FAIL)

> **NOTE**: Constitution + FR-011 mandate TDD. Write these tests FIRST, run them, and confirm they FAIL before starting any GREEN implementation task in this phase.

- [ ] T018 [P] [US1] 🔴 RED: Integration test for GET request execution and terminal output in tests/integration/test_get_request.rs
- [ ] T019 [P] [US1] 🔴 RED: Unit tests for executor httpYac invocation (file path + line number argument construction) in tests/unit/executor_test.rs
- [ ] T020 [P] [US1] 🔴 RED: Unit tests for response formatter (status line, headers, body) for GET responses in tests/unit/response_formatter_test.rs

### GREEN Implementation for User Story 1 (make paired RED tests pass)

- [ ] T021 [US1] 🟢 GREEN: Implement executor module: invoke httpYac via Zed task API with file path and line number in src/executor.rs (make T019 pass)
- [ ] T022 [US1] 🟢 GREEN: Implement response formatter (status line, headers, body) for GET responses in src/response_formatter.rs (make T020 pass)
- [ ] T023 [US1] 🟢 GREEN: Wire "Send Request" command in src/main.rs to parse request under cursor, execute, and format response (depends on T015, T021, T022; make T018 pass)
- [ ] T024 [US1] 🟢 GREEN: Display formatted response in Zed terminal panel via src/main.rs (make T018 terminal-output assertion pass)

**Checkpoint**: At this point, User Story 1 should be fully functional and testable independently. All RED tests for US1 must now be GREEN.

---

## Phase 4: User Story 2 - Handle Request Errors Gracefully (Priority: P2)

**Goal**: Display clear, user-friendly error messages when an HTTP request fails (invalid URL, network failure, server error, tool not installed).

**Independent Test**: Send requests with an invalid URL, a non-existent domain, and a 4xx/5xx endpoint, then verify appropriate, descriptive error messages appear in the terminal.

### RED Tests for User Story 2 (write first, confirm FAIL)

- [ ] T025 [P] [US2] 🔴 RED: Unit tests for parse error variants (invalid method, invalid URL, missing body, cursor not on request) in tests/unit/error_handler_test.rs
- [ ] T026 [P] [US2] 🔴 RED: Integration tests for invalid URL, network failure, and 4xx/5xx server errors in tests/integration/test_errors.rs
- [ ] T027 [P] [US2] 🔴 RED: Unit tests for execution error handling (tool not installed, tool execution failure, network error, timeout) in tests/unit/executor_test.rs
- [ ] T028 [P] [US2] 🔴 RED: Unit tests for user-friendly error message formatting for terminal display in tests/unit/error_handler_test.rs

### GREEN Implementation for User Story 2 (make paired RED tests pass)

- [ ] T029 [US2] 🟢 GREEN: Implement parse error detection (invalid method, invalid URL, invalid header, cursor not on request) in src/request_parser.rs (make T025 pass)
- [ ] T030 [US2] 🟢 GREEN: Implement execution error handling (tool not installed, tool execution failure, network error, timeout) in src/executor.rs (make T027 pass)
- [ ] T031 [US2] 🟢 GREEN: Implement user-friendly error message formatting for terminal display in src/error_handler.rs (make T028 pass)
- [ ] T032 [US2] 🟢 GREEN: Surface errors (parse and execution) in terminal panel via src/main.rs (make T026 pass)

**Checkpoint**: At this point, User Stories 1 AND 2 should both work independently. All RED tests for US2 must now be GREEN.

---

## Phase 5: User Story 3 - Use Basic HTTP Methods and Headers (Priority: P3)

**Goal**: Support common HTTP methods (GET, POST, PUT, DELETE, PATCH) and custom headers (including authentication headers) in `.http` request blocks.

**Independent Test**: Create requests using each supported method with custom headers and a JSON body, then verify the requests are sent correctly and the appropriate responses are displayed.

### RED Tests for User Story 3 (write first, confirm FAIL)

- [ ] T033 [P] [US3] 🔴 RED: Unit tests for header parsing (`FieldName: FieldValue` format) in tests/unit/request_parser_test.rs
- [ ] T034 [P] [US3] 🔴 RED: Unit tests for request body parsing (JSON, form data) in tests/unit/request_parser_test.rs
- [ ] T035 [P] [US3] 🔴 RED: Unit tests for HTTP method validation (GET, POST, PUT, DELETE, PATCH accepted; unsupported rejected) in tests/unit/request_parser_test.rs
- [ ] T036 [P] [US3] 🔴 RED: Integration tests for POST, PUT, DELETE, PATCH with headers and body in tests/integration/test_methods.rs

### GREEN Implementation for User Story 3 (make paired RED tests pass)

- [ ] T037 [US3] 🟢 GREEN: Extend parser to parse full request headers in src/request_parser.rs (make T033 pass)
- [ ] T038 [US3] 🟢 GREEN: Extend parser to parse request body (after blank line following headers) in src/request_parser.rs (make T034 pass)
- [ ] T039 [US3] 🟢 GREEN: Validate supported HTTP methods (GET, POST, PUT, DELETE, PATCH) and reject unsupported methods in src/request_parser.rs (make T035 pass)
- [ ] T040 [US3] 🟢 GREEN: Pass parsed headers and body to external tool (httpYac) in src/executor.rs (make T036 pass)

**Checkpoint**: All user stories should now be independently functional. All RED tests for US3 must now be GREEN.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Edge cases, documentation, and constitution compliance checks that affect multiple user stories

> Edge-case handling tasks modify production code and require RED tests first per FR-011. Documentation and CI/tooling tasks are non-production and exempt from test-first ordering.

### RED Tests for Edge Cases (write first, confirm FAIL)

- [ ] T041 [P] 🔴 RED: Unit tests for cursor-not-on-request fallback behavior in tests/unit/request_parser_test.rs
- [ ] T042 [P] 🔴 RED: Unit tests for external-tool-not-installed graceful error in tests/unit/executor_test.rs
- [ ] T043 [P] 🔴 RED: Unit tests for very large response body (>10MB) truncation/limiting in tests/unit/response_formatter_test.rs
- [ ] T044 [P] 🔴 RED: Unit tests for concurrent request handling in tests/unit/executor_test.rs
- [ ] T045 [P] 🔴 RED: Unit tests for malformed request detection (missing URL, invalid method) in tests/unit/request_parser_test.rs

### GREEN Implementation for Edge Cases (make paired RED tests pass)

- [ ] T046 [P] 🟢 GREEN: Handle edge case: cursor not on a valid request line (fallback to nearest request or clear message) in src/request_parser.rs (make T041 pass)
- [ ] T047 [P] 🟢 GREEN: Handle edge case: external tool (httpYac) not installed or not in PATH with graceful error message in src/executor.rs (make T042 pass)
- [ ] T048 [P] 🟢 GREEN: Handle edge case: very large response bodies (>10MB) with truncation/limiting in src/response_formatter.rs (make T043 pass)
- [ ] T049 [P] 🟢 GREEN: Handle edge case: concurrent requests sent in quick succession in src/executor.rs (make T044 pass)
- [ ] T050 [P] 🟢 GREEN: Handle edge case: malformed HTTP requests (missing URL, invalid method) with descriptive errors in src/request_parser.rs (make T045 pass)

### Documentation & CI Compliance (non-production; exempt from test-first ordering)

- [ ] T051 [P] Write user documentation: README.md, USAGE.md, CONTRIBUTING.md, ARCHITECTURE.md in docs/
- [ ] T052 Configure CI workflow to enforce TDD compliance: reject PRs adding/modifying production code without a corresponding failing-first test (per SC-006 and constitution) in .github/workflows/ci.yml
- [ ] T053 Verify `cargo clippy -- -D warnings` passes with zero warnings
- [ ] T054 Verify `cargo fmt --check` passes
- [ ] T055 Verify 90% test coverage via `cargo tarpaulin` or `cargo-llvm-cov` per constitution
- [ ] T056 Run quickstart.md validation scenarios (if quickstart.md is later added)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies - can start immediately (non-production; TDD-exempt)
- **Foundational (Phase 2)**: Depends on Setup completion - BLOCKS all user stories (RED tests T006–T009, T014, T016 before GREEN T010–T013, T015, T017)
- **User Stories (Phase 3+)**: All depend on Foundational phase completion
  - User stories can proceed in parallel (if staffed) or sequentially in priority order (P1 → P2 → P3)
  - Within each story: RED tests MUST be written and fail before any GREEN implementation
- **Polish (Phase 6)**: Depends on all desired user stories being complete

### TDD Ordering (Within Every Phase)

For every production-code unit, the order is strictly:

1. **RED 🔴**: Write the test specifying intended behavior; run it; confirm it FAILS (compilation failure counts as a failing state only if the test is otherwise well-formed)
2. **GREEN 🟢**: Write/modify the minimum production code to make the paired RED test pass
3. **REFACTOR**: Clean up while keeping tests green (folded into GREEN tasks; no separate task)

A GREEN task MUST NOT be started until its paired RED task is committed and observed failing. A RED task and its paired GREEN task are a single logical unit; the `[P]` marker on a RED task indicates it can run in parallel with OTHER RED tasks (different files), not with its own GREEN pair.

### User Story Dependencies

- **User Story 1 (P1)**: Can start after Foundational (Phase 2) - No dependencies on other stories
- **User Story 2 (P2)**: Can start after Foundational (Phase 2) - Independent of US1 but should be independently testable
- **User Story 3 (P3)**: Can start after Foundational (Phase 2) - Extends parser with headers/body; independent of US1/US2 at the story level

### Parallel Opportunities

- All Setup tasks marked [P] can run in parallel (T002–T005)
- All Foundational RED tests marked [P] can run in parallel (T006–T009); T014 and T016 after their type deps
- All RED tests within a user story marked [P] can run in parallel (they target different test files/assertions)
- Once Foundational phase completes, all user stories can start in parallel (if team capacity allows), each beginning with its RED tests
- Different user stories can be worked on in parallel by different team members
- Polish edge-case RED tests (T041–T045) and documentation tasks (T051) can run in parallel

---

## Parallel Example: User Story 1 (RED phase)

```bash
# Launch all RED tests for User Story 1 together (different files/assertions):
Task: "RED: Integration test for GET request execution in tests/integration/test_get_request.rs"
Task: "RED: Unit tests for executor httpYac invocation in tests/unit/executor_test.rs"
Task: "RED: Unit tests for response formatter for GET responses in tests/unit/response_formatter_test.rs"

# Then GREEN implementation (sequential due to dependencies):
Task: "GREEN: Implement executor module in src/executor.rs"
Task: "GREEN: Implement response formatter in src/response_formatter.rs"
Task: "GREEN: Wire Send Request command in src/main.rs"
```

---

## Parallel Example: User Story 3 (RED phase)

```bash
# Launch all RED tests for User Story 3 together:
Task: "RED: Unit tests for header parsing in tests/unit/request_parser_test.rs"
Task: "RED: Unit tests for body parsing in tests/unit/request_parser_test.rs"
Task: "RED: Unit tests for method validation in tests/unit/request_parser_test.rs"
Task: "RED: Integration tests for POST/PUT/DELETE/PATCH in tests/integration/test_methods.rs"

# Then GREEN implementation:
Task: "GREEN: Extend parser for headers in src/request_parser.rs"
Task: "GREEN: Extend parser for body in src/request_parser.rs"
Task: "GREEN: Validate supported methods in src/request_parser.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup (TDD-exempt)
2. Complete Phase 2: Foundational (CRITICAL - blocks all stories; RED then GREEN)
3. Complete Phase 3: User Story 1 (RED tests T018–T020 first, then GREEN T021–T024)
4. **STOP and VALIDATE**: Send a GET request from a `.http` file and verify the response in the terminal; confirm all US1 RED tests are now GREEN
5. Deploy/demo if ready

### Incremental Delivery

1. Complete Setup + Foundational → Foundation ready
2. Add User Story 1 → Test independently (RED→GREEN) → Deploy/Demo (MVP!)
3. Add User Story 2 → Test independently (RED→GREEN) → Deploy/Demo
4. Add User Story 3 → Test independently (RED→GREEN) → Deploy/Demo
5. Each story adds value without breaking previous stories

### Parallel Team Strategy

With multiple developers:

1. Team completes Setup + Foundational together (RED-first within Foundational)
2. Once Foundational is done:
   - Developer A: User Story 1 (RED tests, then executor + response formatter + command wiring)
   - Developer B: User Story 2 (RED tests, then error handling + error messages)
   - Developer C: User Story 3 (RED tests, then header/body parsing + method validation)
3. Each developer enforces RED-before-GREEN within their story
4. Stories complete and integrate independently

---

## Notes

- [P] tasks = different files, no dependencies (applies to RED-to-RED and GREEN-to-GREEN parallelism; a GREEN task always depends on its paired RED task)
- [Story] label maps task to specific user story for traceability
- 🔴 RED = test-first task (must FAIL before paired GREEN); 🟢 GREEN = implementation task (must make paired RED pass)
- Every production code change has a paired failing-first test per FR-011 / SC-006 / constitution TDD mandate
- Non-production artifacts (Cargo.toml, extension.toml, languages/*, rustfmt.toml, .clippy.toml, docs/, CI workflow) are TDD-exempt per constitution
- Commit after each RED→GREEN pair or logical group using Conventional Commits (Angular convention)
- Stop at any checkpoint to validate story independently
- Avoid: vague tasks, same file conflicts, cross-story dependencies that break independence, starting GREEN before RED is observed failing
- External tool delegation (httpYac) is an intentional transitional architecture per plan.md; structure code to allow future replacement with native Rust execution
