# Tasks: Enhanced Language Support & Multi-Request Management

**Input**: Design documents from `/specs/002-enhanced-language-support/`

**Prerequisites**: plan.md (required), spec.md (required for user stories), research.md, data-model.md, contracts/

**Tests**: Test tasks are MANDATORY and follow a Test-First (Red-Green-Refactor) discipline. The constitution (`.specify/memory/constitution.md`) mandates TDD for all production code. Per SC-007, all parser, formatter, and completion code paths must achieve at least 90% test coverage. Non-production artifacts (grammar configs, syntax highlight queries, extension manifests, documentation, shell scripts) are exempt from test-first ordering.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions
- **RED 🔴**: Test-first task — write the test, run it, confirm it FAILS before the paired implementation task
- **GREEN 🟢**: Implementation task — make the paired RED test pass (and only that behavior)

## Path Conventions

- **Zed extension (single project)**: `src/`, `tests/`, `languages/`, `scripts/`, `docs/` at repository root
- Paths follow the structure defined in `plan.md`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Prepare project structure for Phase 2 features — grammar integration, language config migration, helper scripts

> Setup tasks produce non-production artifacts (manifests, configs, scripts). Per the constitution TDD mandate, these are EXEMPT from test-first ordering.

- [x] T001 Baseline verification: run `cargo test` to confirm all 36 Phase 1 tests still pass
- [x] T002 [P] Pin `rest-nvim/tree-sitter-http` grammar in `extension.toml` under `[grammars.http]`
- [x] T003 [P] Migrate `languages/http.toml` to `languages/http/config.toml` with `grammar = "http"` field and `path_suffixes = ["http", "rest"]`
- [x] T004 [P] Create stdin-wrapper formatter script `scripts/kulala-fmt-stdin` (reads stdin to temp file, runs `kulala-fmt format`, outputs stdout)
- [x] T005 [P] Add `[language_servers.kulala-ls]` declaration in `extension.toml`

**Checkpoint**: Grammar pinned, language config migrated, formatter wrapper created, LSP declared. All Phase 1 tests still green.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core Rust code changes that ALL user stories depend on — parser enhancements, data model updates, extension registration

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

### RED Tests for Foundational

- [x] T006 [P] RED 🔴 Write `parse_file` unit tests in `tests/unit/request_parser_test.rs`: test 3-block file produces 3 requests, single-request file produces 1, empty file produces 0, comment-only file produces 0, trailing `###` without block produces no extra request, malformed block skipped with warning
- [x] T007 [P] RED 🔴 Write `file_number` ordering tests in `tests/unit/request_parser_test.rs`: verify `file_number` is assigned sequentially and stable across re-parses
- [x] T008 RED 🔴 Write `find_request_by_number` unit tests in `tests/unit/request_parser_test.rs`: verify O(1) lookup by file_number, out-of-range returns None

### GREEN Implementations for Foundational

- [x] T009 GREEN 🟢 Implement `FileContext::parse_file()` in `src/request_parser.rs`: split content at `###`, delegate to `parse_request_block()`, assign file_number, skip malformed blocks with `eprintln!` warning. Must pass T006.
- [x] T010 GREEN 🟢 Add `file_number: usize` field to `HttpRequest` in `src/request_parser.rs` and update `HttpRequestBuilder` and all constructors. Update `FileContext::new()` signature to auto-call `parse_file()`. Must pass T007.
- [x] T011 GREEN 🟢 Implement `FileContext::find_request_by_number()` in `src/request_parser.rs`. Must pass T008.
- [x] T012 Update `src/lib.rs`: replace placeholder `ZedRestClientExtension` with real `impl zed_extension_api::Extension` including `new()`, `language_server_command()` for kulala-ls discovery, and shell for command registration. Wire `register_extension!()` macro.

**Checkpoint**: Foundation ready — parser handles multi-request files, extension registers with Zed, LSP integration skeleton in place. All Phase 1 + Phase 2 tests green.

---

## Phase 3: User Story 1 - Syntax Highlighting (Priority: P1) 🎯 MVP

**Goal**: Full syntax highlighting for `.http` and `.rest` files using `rest-nvim/tree-sitter-http` grammar

**Independent Test**: Open any `.http` file with method, URL, headers, body, comment — verify at least 5 distinct token types colored differently by visual inspection

> Grammar configs and Tree-sitter queries are non-production artifacts. Per constitution, exempt from test-first ordering.

### Implementation for User Story 1

- [x] T013 [P] [US1] Rewrite `languages/http/highlights.scm` targeting `rest-nvim/tree-sitter-http` node names: map `(method)` → `@function.method`, `(target_url)` → `@string.special.url`, `(header name: (name) ...)` → `@property`, `(header value: (value) ...)` → `@string`, `(comment)` → `@comment`, `(json_body)` → `@string.special`, `(xml_body)` → `@string.special`, `(request_separator)` → `@comment.documentation`
- [x] T014 [P] [US1] Create `languages/http/injections.scm` for embedded JSON/XML highlighting: inject `json` into `(json_body)`, inject `xml` into `(xml_body)`
- [x] T015 [P] [US1] Create `languages/http/brackets.scm` for bracket matching on `{`, `}`, `[`, `]`, `(`, `)`, `<`, `>`
- [x] T016 [US1] Verify syntax highlighting end-to-end: build extension, open `test-highlight.http` with method/URL/headers/JSON body/XML body/comments/`###`, confirm all colors render correctly in Zed

**Checkpoint**: `.http` files display full syntax highlighting with embedded JSON/XML. `.rest` files get same treatment.

---

## Phase 4: User Story 2 & 3 - Multi-Request Parsing & Cursor-Aware Execution (Priority: P1)

**Goal**: File-level parsing produces independent request blocks; Send Request command executes only the block under cursor

**Independent Test**: Create file with 3 requests, place cursor in request #2, run send → only request #2 content appears in terminal

> Note: US2 (parsing) and US3 (execution) are tightly coupled — US3 depends on US2's parse_file(). They are combined into one phase because US3 requires US2's artifacts and neither can be independently tested without the other in practice (cursor-aware execution IS the test for multi-request parsing).

### RED Tests for US2+US3

- [x] T017 [P] RED 🔴 Write integration test for `parse_file()` with 3-block file in `tests/unit/request_parser_test.rs`: assert 3 requests, correct methods (GET, POST, PUT), correct file_numbers (0, 1, 2), correct URLs; add edge cases: empty file, comment-only, trailing `###`, file starting with `###`
- [x] T018 RED 🔴 Write cursor-mapping tests in `tests/unit/request_parser_test.rs`: cursor in request #2 of 3-request file returns request #2; cursor on `###` line returns the following request; cursor in empty area before first request returns request #1; cursor in empty file returns None
- [x] T019 RED 🔴 Write `FileContext::new()` constructor tests: verify auto-parsing, verify `separator_indexes` populated correctly, verify requests sorted by `file_number`

### GREEN Implementations for US2+US3

- [x] T020 [P] [US2] Implement `parse_file()` body in `src/request_parser.rs` (GREEN for T006 from Foundational; verify T017 passes)
- [x] T021 [US2] Implement `separator_indexes` population in `FileContext::new()` in `src/request_parser.rs` — map each `###` line to the `file_number` of the request that follows it
- [x] T022 [US3] Wire cursor-aware request extraction in `src/lib.rs` command handler: read cursor position from editor, create `FileContext`, call `find_request_at_cursor()`, fall back to `find_nearest_request()`, extract request block text, pass to executor
- [x] T023 [US3] Implement "No requests found" user-facing message when `FileContext.requests` is empty after parsing

**Checkpoint**: Multi-request files parsed correctly. Cursor-aware execution works. All tests T017-T019 pass.

---

## Phase 5: User Story 4 - Intelligent Autocompletion (Priority: P2)

**Goal**: Autocompletion for HTTP methods, header names, and MIME types via `kulala-ls` LSP integration

**Independent Test**: Open `.http` file, type `GE` → `GET` appears in completion list. Type `Content-` → `Content-Type` appears.

> LSP integration involves the Rust API surface (testable) but the actual completion behavior is provided by an external tool and validated manually.

### RED Tests for US4

- [x] T024 RED 🔴 Write `language_server_command()` tests in `tests/unit/main_test.rs` (or new `tests/unit/extension_test.rs`): verify command struct produced when `kulala-ls` is findable, verify error returned when not findable (mock via environment or test-only PATH manipulation)
- [x] T025 RED 🔴 Write graceful fallback tests: extension initializes without crash when `kulala-ls` is not installed (verify no panic, `language_server_command` returns `Err`)

### GREEN Implementations for US4

- [x] T026 GREEN 🟢 Implement `language_server_command()` in `src/lib.rs`: call `worktree.which("kulala-ls")`, return `Ok(Command { command: path, args: vec!["--stdio".into()], env: HashMap::new() })` on success, return `Err("kulala-ls not found. Install with: npm install -g @mistweaverco/kulala-ls")` on failure. Must pass T024, T025.
- [x] T027 [US4] Verify end-to-end manually: install `kulala-ls`, open `.http` file, type `PO` → see `POST`/`PATCH` in completions, `Cont` → see `Content-Type`, `Content-Type: app` → see `application/json`
- [x] T028 [US4] Document LSP setup in `README.md` and `USAGE.md`: prerequisites (Node.js), install command, what completions to expect, how to verify it's working

**Checkpoint**: Completions work when LSP is installed. Extension works without LSP (no crash, Zed falls back to word completion).

---

## Phase 6: User Story 5 - File Formatting (Priority: P3)

**Goal**: Format `.http` files via `kulala-fmt` wrapper script, configured in user's Zed settings

**Independent Test**: Create messy `.http` file, format it → buffer replaced with clean output, cursor preserved

> The formatter script (shell) is a non-production artifact exempt from TDD. The Rust-side validation logic IS testable.

### RED Tests for US5

- [x] T029 RED 🔴 Write wrapper script validation tests: test that `scripts/kulala-fmt-stdin` produces clean output given valid input, test that it exits non-zero given malformed input (validate before implementing the wrapper)
- [x] T030 RED 🔴 Write `check-tools` command tests: verify the extension can detect whether `kulala-fmt` is on PATH and produce appropriate message (use test-only PATH manipulation)

### GREEN Implementations for US5

- [x] T031 [P] [US5] Implement `scripts/kulala-fmt-stdin` wrapper: `#!/bin/bash`, `set -e`, `mktemp --suffix=.http`, `trap` cleanup, `cat` stdin to temp, `kulala-fmt format "$tmp"`, `cat` temp back to stdout. Make executable (`chmod +x`).
- [x] T032 [US5] Add `check-tools` command in `src/lib.rs`: check for `httpyac`, `kulala-ls`, `kulala-fmt` on PATH, output availability status to terminal. Must pass T030.
- [x] T033 [US5] Document formatting setup in `USAGE.md`: how to install `kulala-fmt`, how to configure Zed `settings.json` with external formatter, how to use `scripts/kulala-fmt-stdin`, format-on-save opt-in, error messages when tool is missing
- [x] T034 [US5] Document formatter in `README.md` feature list: mention formatting as a supported feature with setup instructions

**Checkpoint**: Formatting works end-to-end. Extension detects tool availability. Documentation complete.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Documentation updates, edge case hardening, final validation

- [x] T035 [P] Update `README.md`: add syntax highlighting, multi-request support, autocompletion, formatting to feature list; add prerequisites section (Node.js, httpYac, optional tools)
- [x] T036 [P] Update `USAGE.md`: full walkthrough for Phase 2 features — opening `.http` files with highlighting, creating multi-request files, installing `kulala-ls` for completions, configuring `kulala-fmt` for formatting, running specific requests from multi-request files
- [x] T037 [P] Update `ARCHITECTURE.md`: document new grammar integration, LSP architecture, formatter wrapper, parser enhancements
- [x] T038 [P] Update `CHANGELOG.md`: add Phase 2 entry with all features, known limitations, upgrade notes
- [x] T039 Run full test suite: `cargo test` — confirm all Phase 1 + Phase 2 tests pass, verify no regressions
- [x] T040 Run coverage check: `cargo tarpaulin` or `cargo llvm-cov` — confirm >=90% coverage per SC-007 and constitution
- [x] T041 Run `cargo clippy -- -D warnings` and `cargo fmt --check` — verify no warnings or formatting issues
- [x] T042 Run quickstart.md validation: execute all 5 scenarios, confirm each produces expected results
- [x] T043 Test without optional tools: uninstall `kulala-ls` and `kulala-fmt`, verify extension still works (open files, execute requests, no crashes)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately
- **Foundational (Phase 2)**: Depends on Setup — BLOCKS all user stories
- **User Story 1 (Phase 3)**: Depends on Foundational — requires T002 (grammar pinned) and T003 (config.toml)
- **User Story 2+3 (Phase 4)**: Depends on Foundational — requires T009, T010, T011 (parser enhancements)
- **User Story 4 (Phase 5)**: Depends on Foundational (T012) — requires `language_server_command()` skeleton
- **User Story 5 (Phase 6)**: Depends on Setup (T004) — requires wrapper script
- **Polish (Phase 7)**: Depends on all desired user stories being complete

### User Story Dependencies

- **US1 (P1)**: Can start after Foundational. No dependencies on other stories. Can proceed in parallel with US2+US3.
- **US2+US3 (P1)**: Can start after Foundational. Requires T009, T010, T011. No dependency on US1. Can proceed in parallel with US1.
- **US4 (P2)**: Can start after Foundational (T012). Independent of US1, US2+US3, US5.
- **US5 (P3)**: Can start after Setup (T004). Fully independent of all other phases.

### Within Each Phase

- RED tests MUST be written and FAIL before GREEN implementation
- Tasks marked [P] can run in parallel within the same phase
- Non-[P] tasks depend on preceding tasks in the same phase

### Parallel Opportunities

```
Phase 2: T006, T007, T008 (all RED tests, different test functions, same file OK) → all [P]
Phase 3: T013, T014, T015 (grammar query files, different files) → all [P]
Phase 4: T017, T018, T019 (different test functions) → all [P]
Phase 5: T024, T025 (different test concerns) → [P]
Phase 6: T029, T030 (different test files) → [P]
Phase 7: T035, T036, T037, T038 (different docs files) → all [P]
```

---

## Parallel Example: Phase 2 Foundational

```bash
# Launch all RED tests together:
Task: "T006 RED - parse_file unit tests in tests/unit/request_parser_test.rs"
Task: "T007 RED - file_number ordering tests in tests/unit/request_parser_test.rs"
Task: "T008 RED - find_request_by_number tests in tests/unit/request_parser_test.rs"

# After RED tests fail, launch GREEN implementation:
Task: "T009 GREEN - implement parse_file() in src/request_parser.rs"
Task: "T010 GREEN - add file_number to HttpRequest in src/request_parser.rs"
Task: "T011 GREEN - implement find_request_by_number() in src/request_parser.rs"
Task: "T012 - update lib.rs extension registration"
```

---

## Implementation Strategy

### MVP First (User Stories 1 + 2+3)

1. Complete Phase 1: Setup
2. Complete Phase 2: Foundational (CRITICAL — blocks all stories)
3. Complete Phase 3: Syntax Highlighting (US1)
4. Complete Phase 4: Multi-Request Parsing & Cursor-Aware Execution (US2+US3)
5. **STOP and VALIDATE**: Open a `.http` file → highlighting works. File with 3 requests → cursor in #2 → send → only #2 executes.
6. This delivers the core developer experience.

### Incremental Delivery

1. Setup + Foundational → Foundation ready
2. Add US1 (Syntax Highlighting) → Test independently → MVP ready!
3. Add US2+US3 (Multi-Request + Cursor Execution) → Test independently → Core workflow complete
4. Add US4 (Autocompletion) → Test independently → Productivity boost
5. Add US5 (Formatting) → Test independently → Polish complete
6. Polish phase → Documentation, coverage, lint → Ship ready

### Parallel Team Strategy

With 2+ developers:

1. Team completes Setup + Foundational together
2. Once Foundational is done:
   - Developer A: US1 (syntax highlighting — grammar queries, injections)
   - Developer B: US2+US3 (parser + execution wiring)
3. US4 and US5 can start any time after their prerequisites
4. All docs tasks (Phase 7) can run in parallel

---

## Notes

- [P] tasks = different files, no dependencies — can run in parallel
- [Story] label maps task to specific user story for traceability
- RED 🔴 tasks must be written and observed FAILING before GREEN 🔴 implementation
- Each user story is independently completable and testable (except US2+US3 which are coupled)
- Commit after each task or logical group
- Stop at any checkpoint to validate story independently
- Grammar configs, highlights.scm, injections.scm, brackets.scm, wrapper scripts, and docs are non-production artifacts — exempt from TDD
- All `.rs` changes require TDD (RED before GREEN)
- Phase 1 tests (36 tests) must remain green throughout

---

## Phase 8: Convergence

**Purpose**: Close gaps found during specification-to-codebase convergence analysis. These tasks address requirements, plan decisions, and acceptance criteria that are not yet fully satisfied by the current implementation.

**Generated**: 2026-07-31 | **Source**: `/speckit.converge` analysis

### CRITICAL — Constitution Violations

- [ ] T044 [P] Create `README.md` at repository root with project purpose, installation, quick-start, feature list (syntax highlighting, multi-request support, autocompletion, formatting), and prerequisites per constitution "Docs or it didn't happen" policy and FR-012 (missing)
- [ ] T045 [P] Create `USAGE.md` at repository root with detailed usage instructions: opening `.http` files with highlighting, creating multi-request files, installing `kulala-ls` for completions, configuring `kulala-fmt` for formatting, running specific requests from multi-request files per FR-012 and constitution mandatory documents (missing)
- [ ] T046 [P] Create `ARCHITECTURE.md` at repository root documenting high-level design, module responsibilities, grammar integration, LSP architecture, formatter wrapper, parser enhancements per constitution mandatory documents (missing)
- [ ] T047 [P] Create `CHANGELOG.md` at repository root with Phase 2 entry listing all features (syntax highlighting, multi-request parsing, cursor-aware execution, autocompletion, formatting), known limitations, and upgrade notes per constitution mandatory documents (missing)

### HIGH — Core Specification Gaps

- [x] T048 Implement `separator_indexes` population in `FileContext::new()` in `src/request_parser.rs` — map each `###` line to the `file_number` of the request that follows it per T021/US2. Add corresponding test in `tests/unit/request_parser_test.rs` verifying populated mappings (partial)
- [x] T049 Implement "No requests found" user-facing message when `FileContext.requests` is empty after parsing per T023/US3 edge cases (missing)
- [x] T050 Add `check-tools` command handler in `src/lib.rs`: check for `httpyac`, `kulala-ls`, `kulala-fmt` on PATH, output availability status to terminal per T032/FR-008. Include graceful error message when `kulala-fmt` is missing per FR-008 (missing)
- [x] T051 Register "Send Request" command in `src/lib.rs` `impl zed::Extension`: read cursor position and file content from editor, create `FileContext`, call `find_request_at_cursor()` with fallback to `find_nearest_request()`, pass extracted request to executor per T022/FR-003 (partial)

### MEDIUM — Quality & Coverage

- [x] T052 Run `cargo tarpaulin` or `cargo llvm-cov` to measure actual test coverage and verify >=90% threshold per SC-007 and constitution 90% rule. Fix any uncovered paths with additional tests (partial)
- [x] T053 Replace placeholder `assert!(true)` tests in `tests/unit/main_test.rs` with real tests that verify extension initialization produces correct `ZedRestClientExtension`, language_server_command returns proper Command struct or appropriate error per T024/T025 and constitution TDD mandate (partial)

### LOW — Code Quality

- [x] T054 Rename `HttpMethod::from_str()` to `HttpMethod::parse()` or implement `std::str::FromStr` trait to resolve clippy `should_implement_trait` warning per constitution lint policy (partial)

---

## Phase 9: Convergence

**Purpose**: Close gaps found during second specification-to-codebase convergence analysis. This run found that all Phase 8 CRITICAL documentation tasks (T044-T047) are satisfied, but a new mandatory document and a second clippy error were discovered.

**Generated**: 2026-08-01 | **Source**: `/speckit.converge` analysis (run 2)

### CRITICAL — Constitution Violations

- [x] T055 Create `CONTRIBUTING.md` at repository root with development setup instructions, test execution commands, coverage measurement commands, CI/CD pipeline explanation, and PR submission guidelines per constitution "Mandatory Documents" policy (missing — not covered by Phase 8 T044-T047)

### LOW — Code Quality

- [x] T056 Replace manual absolute difference in `find_nearest_request()` in `src/request_parser.rs` (lines ~315-323) with `cursor.line.abs_diff(request.line_range.0)` to resolve clippy `manual_abs_diff` warning per constitution lint policy. Separate from T054 which addresses `should_implement_trait` only (partial)

### Previously Updated (Phase 8 Status)

Tasks T044-T047 (READ.md, USAGE.md, ARCHITECTURE.md, CHANGELOG.md) from Phase 8 are now satisfied. Tasks T048-T054 remain pending for `/speckit.implement`.
