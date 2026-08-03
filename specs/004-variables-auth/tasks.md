# Tasks: Variables System & Core Authentication

**Input**: Design documents from `/specs/004-variables-auth/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Test tasks ARE included — the project constitution mandates TDD (failing-first tests before production code) for every task, and covers `src/variables/` at ≥90%.

**Organization**: Tasks are grouped by user story to enable independent implementation and testing of each story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1–US5)
- Include exact file paths in descriptions

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Project initialization and basic structure.

- [ ] T001 Create the `src/variables/` module tree (`src/variables/mod.rs`, `resolver.rs`, `environment.rs`, `dynamic.rs`, `response_store.rs`, `auth.rs`) and declare the module in `src/lib.rs` behind a stub `pub mod variables;`
- [ ] T002 [P] Extend `ExecutionError` in `src/error_handler.rs` with the new variants `UndefinedVariable(String)`, `VariableCycle(String)`, `InvalidEnvironmentFile(String)`, `ExtractionFailure(String)`, `InvalidDynamicArgs(String)`, `InvalidAuthDirective(String)` plus their `Display` messages (see `contracts/variables-engine.md` Error Mapping)
- [ ] T003 [P] Add the new `ExecutionError` variants from T002 to the `tests/unit/error_handler_test.rs` suite
- [ ] T004 [P] Update `.gitignore` to ignore `environments.json` and `http-client.env.json` at the workspace root alongside the existing `.env*` rule

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core infrastructure that MUST be complete before ANY user story can be implemented.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [ ] T005 Create `src/variables/resolver.rs` `ResolutionReport`/`ResolutionEntry`/`VariableKind`/`VariableIssue` structs (fields per `data-model.md` §4) with the redaction rule: environment-like sources render `"***"`, only dynamic values display literally (FR-009)
- [ ] T006 [P] Write the failing-first test module `tests/unit/variables_resolver_test.rs` for placeholder scanning, precedence order, and the ResolutionReport shape — run `cargo test` to confirm it FAILS before T007
- [ ] T007 Implement the `VariableResolver` core in `src/variables/resolver.rs`: `{{...}}` tokenizer, `resolve(input, scopes) -> ResolutionResult`, first-hit precedence chain (request scope → dynamic → env/`.env` → process env, FR-011), echo-level tests to green (TDD Red-Green)
- [ ] T008 [P] Write the failing-first test module `tests/unit/variables_environment_test.rs` for JSON environment parsing, `.env` parsing, active-environment switching, and the no-environment fallback — confirm FAIL before T009
- [ ] T009 Implement `src/variables/environment.rs` `EnvironmentManager`: `load(text, source)`, `lookup(name)` (active env → `.env`), `set_active(Option<String>)`, `active_name()`; `InvalidEnvironmentFile` on malformed JSON (FR-001, FR-002, FR-003); `.env` at workspace root as secondary source (FR-003)
- [ ] T010 [P] Wire `EnvironmentManager` file loading into the extension using `Worktree::read-text-file()` against `envs.json`/`http-client.env.json`/`.env` at the worktree root (host callout per `research.md` #1), with `std::fs` relative-path fallback; store per-launch in-memory active selection behind `EnvironmentManager` (persistence constraint per `research.md` #2)

**Checkpoint**: Foundation ready — resolver, environment manager, and error variants exist and are unit-tested. User story implementation can now begin in parallel.

---

## Phase 3: User Story 1 - Manage Environments & Switch Between Them (Priority: P1) 🎯 MVP

**Goal**: Define `environments.json` at the workspace root, list named environments via a command, switch the active environment (persisted for the session), reflect it in the status bar, and resolve requests against the active values — with redacted logging.

**Independent Test**: Create `environments.json` with `dev`/`prod`; run `Set Environment`, pick `dev`; verify the active name appears in the status bar and that `GET {{base_url}}/users` dispatches to the `dev` value with no raw value logged (quickstart scenario 1).

### Tests for User Story 1

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation.**

- [ ] T011 [P] [US1] Unit test `set_active_sets_active_environment` in `tests/unit/variables_environment_test.rs` (switching `env` → `prod` returns `prod` and serves its values; no restart/reload)
- [ ] T012 [US1] Failing-first test for the `Set Environment` slash command and status-bar indicator, wired through `ZedRestClientExtension` in `tests/unit/main_test.rs` — run to confirm FAIL before T013

### Implementation for User Story 1

- [ ] T013 [US1] Implement `active_name()`/`set_active()` public surface on `EnvironmentManager` in `src/variables/environment.rs` (already built — expose any missing accessor needed by the command)
- [ ] T014 [US1] Add the `set-environment` slash command branch to `run_slash_command` in `src/lib.rs` that lists environment names, accepts a selection arg, calls `EnvironmentManager::set_active`, and returns the new active name as `SlashCommandOutput`
- [ ] T015 [US1] Emit the active environment name (e.g., `dev`) in the `check-tools`/status output block in `src/lib.rs` so it appears in the status bar (FR-002 indicator); no raw values, redaction rule applies (FR-009)

**Checkpoint**: User Story 1 is fully functional and testable independently.

---

## Phase 4: User Story 2 - Resolve Variables Everywhere via `{{variable}}` (Priority: P1)

**Goal**: Resolve `{{var}}` in request lines, headers, and bodies before dispatch, recursively with cycle detection and a fixed precedence chain; undefined variables block execution (no squiggle — documented host-API deviation).

**Independent Test**: `.http` file with `{{var}}` in URL, header, and body resolves all three against the active env; `{{undefined_var}}` blocks execution with a clear error (quickstart scenarios 2, 3, 4).

### Tests for User Story 2

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation.**

- [ ] T016 [P] [US2] Failing-first test `resolves_url_header_and_body` in `tests/unit/variables_resolver_test.rs` — one input string with placeholders across URL/header/body shapes resolves in a single pass
- [ ] T017 [P] [US2] Failing-first test `nested_resolution_stops_at_cycle` in `tests/unit/variables_resolver_test.rs` (a→b→a yields `VariableCycle`, never hangs; depth cap honored)
- [ ] T018 [P] [US2] Failing-first test `undefined_variable_blocks_execution` in `tests/unit/executor_contract_test.rs` — resolve failure returns `UndefinedVariable`, request is NOT dispatched
- [ ] T019 [US2] Failing-first test for the resolution report listing per-variable outcomes with redacted values (`"***"`) in `tests/unit/variables_resolver_test.rs`

### Implementation for User Story 2

- [ ] T020 [US2] Complete `VariableResolver` recursion + cycle detection + depth cap in `src/variables/resolver.rs` (builds on T007; produces `VariableIssue { line, col, message }` list for future diagnostics)
- [ ] T021 [US2] Add `validate/execute` integration in `src/executor.rs`: resolve URL → headers → body before `NativeHttpRequest::try_from`; on any failed report entry return the first `UndefinedVariable`/`VariableCycle` error (blocking, FR-005)
- [ ] T022 [US2] Render the `ResolutionReport` (resolved names, redacted values, failure reasons) into the panel output for the `send-request`/`re-run` branches in `src/lib.rs`
- [ ] T023 [US2] Surface undefined-variable blocking on the existing `send-request` path in `src/lib.rs`, mapping the resolver failure through `ExecutionStatus::Failed` and a clear error naming the variable (FR-005/FR-010); no in-editor squiggle (documented deviation — see `plan.md` Complexity Tracking)

**Checkpoint**: User Stories 1 AND 2 both work independently.

---

## Phase 5: User Story 3 - Generate Dynamic Values with System Variables (Priority: P2)

**Goal**: Support `$guid`, `$timestamp`, `$datetime [fmt]`, `$randomInt min max`, `$processEnv NAME`, `$dotenv NAME`, all generated at request time with deterministic-format correctness and usage errors on bad args.

**Independent Test**: Request with all six variables; assert formats (UUIDv4, epoch ±5s, ISO-8601/`dd/MM/yyyy`, `[min,max]`, real `$PATH`, `.env` value) and that the random ones change between runs (quickstart scenario 5, 6).

### Tests for User Story 3

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation.**

- [ ] T024 [P] [US3] Failing-first per-generator tests in `tests/unit/variables_dynamic_test.rs`: guid matches UUIDv4 regex and differs on second call; timestamp within ±5s of now
- [ ] T025 [P] [US3] Failing-first tests in `tests/unit/variables_dynamic_test.rs`: datetime default → `%Y-%m-%dT%H:%M:%SZ`, custom format honored; randomInt in inclusive range; processEnv returns real `PATH`; dotenv resolves a parsed `.env` key

### Implementation for User Story 3

- [ ] T026 [US3] Implement `src/variables/dynamic.rs` generators (clean-room guid/randomInt per `research.md` #3; `chrono` datetime; `std::env` read; `.env` map read) in `tests/...`-driven green cycle (TDD)
- [ ] T027 [US3] Add dynamic-variable dispatch to the resolver's precedence chain step 2 in `src/variables/resolver.rs` (white-space arg split; `InvalidDynamicArgs` on wrong count/non-integer/bad format)

**Checkpoint**: User Stories 1–3 all work independently.

---

## Phase 6: User Story 4 - Capture & Reuse Response Variables (Priority: P2)

**Goal**: Parse `@name = response.body.path` declaration lines, capture values from the most recent JSON response in the same file, and make them the highest-precedence resolution scope; clear on file close or explicit command.

**Independent Test**: Login request returning `{"token": "abc123"}` followed by `@token = response.body.token`, then a profile request with `Authorization: Bearer {{token}}` resolves the token; running profile before login blocks (quickstart scenarios 7, 8, 12).

### Tests for User Story 4

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation.**

- [ ] T028 [P] [US4] Failing-first test for `@name = response.body.path` parsing in `tests/unit/request_parser_test.rs` (dotted fields and `[n]` indices registered as ordered `CaptureDef`s)
- [ ] T029 [P] [US4] Failing-first test for JSON extraction in `tests/unit/variables_response_store_test.rs`: valid path captures value; missing path / non-JSON → `ExtractionFailure` with the path named (FR-012)

### Implementation for User Story 4

- [ ] T030 [US4] Extend `FileContext::parse_request_block` in `src/request_parser.rs` to parse `@name = response.body.path` definition lines preceding a request and attach ordered `CaptureDef`s (reusing the existing `name`-field wiring pattern)
- [ ] T031 [US4] Implement `src/variables/response_store.rs` `ResponseVariableStore`: per-file `HashMap` keyed by file URI, `register_captures`, `capture_from_response` (`serde_json::Value` tree walk per `research.md` #6), `clear_file`, and `Clear Variables` handling in `src/lib.rs` (US4 AS3/AS4)
- [ ] T032 [US4] Register the response-variable store as precedence scope 1 in the resolver chain in `src/variables/resolver.rs` (FR-011); wire `send-request` in `src/lib.rs` to capture declared paths from each response after a successful dispatch (FR-007)
- [ ] T033 [US4] Clear per-file captures when a file parse is superseded (new buffer) or the `Clear Variables` command runs, in `src/variables/response_store.rs` and `src/lib.rs`

**Checkpoint**: User Stories 1–4 all work independently.

---

## Phase 7: User Story 5 - Authenticate with Basic & Bearer Natively (Priority: P2)

**Goal**: Express Basic and Bearer auth via standard headers with variables or a dedicated `@auth` directive; produce standards-correct `Authorization` headers natively with no credentials logged.

**Independent Test**: `@auth basic {{username}} {{password}}` and `Authorization: Basic {{u}}:{{p}}` both yield the base64 of `admin:s3cret` (`YWRtaW46czNjcmV0`); `@auth bearer {{token}}` yields `BearER <resolved>` (quickstart scenarios 9, 10).

> Note: the tests pin the exact header value from the spec's SC-006 example: `admin:s3cret` → `Basic YWRtaW46czNjcmV0` and `Bearer <token>`.

### Tests for User Story 5

> **NOTE: Write these tests FIRST, ensure they FAIL before implementation.**

- [ ] T034 [P] [US5] Failing-first test for `@auth` parsing in `tests/unit/request_parser_test.rs` (`basic u p`, `bearer t`, `none`; bad arg count → `InvalidAuthDirective`)
- [ ] T035 [P] [US5] Failing-first test for header construction in `tests/unit/variables_auth_test.rs`: Basic `admin:s3cret` → `Basic YWRtaW46czNjcmV0`; Bearer → `Bearer <token>`; undefined credential → `UndefinedVariable` (blocking)

### Implementation for User Story 5

- [ ] T036 [US5] Implement `src/variables/auth.rs`: RFC-4648 base64 encoder (~30 lines, pure), `AuthDirective` enum, `build_authorization_header(directive, resolver, scopes)` returning the `Authorization` pair (ASCII guard; non-ASCII → `InvalidAuthDirective`)
- [ ] T037 [US5] Add `@auth <scheme> <args>` parsing in `src/request_parser.rs` into the `HttpRequest` as an `auth: Option<AuthDirective>` field (new field; see `data-model.md` §8)
- [ ] T038 [US5] In `src/executor.rs`, before dispatch: if the request carries an `auth` directive, resolve credentials via the resolver, set/resolve the `Authorization` header, then dispatch through the existing `http::client` path (FR-008); plain `Authorization:` header lines need no handling (resolution fills them in)

**Checkpoint**: User Stories 1–5 all work independently.

---

## Phase N: Polish & Cross-Cutting Concerns

**Purpose**: Improvements that affect multiple user stories (security redaction, documentation, coverage).

- [ ] T039 [P] Enforce the redaction rule at the logging boundary in `src/variables/` and `src/lib.rs` (FR-009): assert via `tests/unit/variables_environment_test.rs` that no raw environment value appears in any debug string produced (SC-007)
- [ ] T040 Add a `VariableIssue`/diagnostic shim module surface in `src/variables/resolver.rs` (exposed list, not published) so a future Zed diagnostics API can consume it without refactor — docstring only, no behavior change
- [ ] T041 Update `README.md` (variables + auth feature summary and env-file setup), `USAGE.md` (environments, `@name`, `@auth`, dynamic variables examples), `ARCHITECTURE.md` (new `src/variables/` module responsibilities + extension API interaction points), and `CHANGELOG.md` per the Living Documentation policy
- [ ] T042 [P] Verify `cargo test` green (existing 32 lib tests + new suites) and `clippy -D warnings`/`rustfmt` clean; confirm `src/variables/` coverage ≥90% via `cargo-llvm-cov` (SC-008)
- [ ] T043 Run `quickstart.md` validation scenarios 1–13 and check off the Definition of Done list in `specs/004-variables-auth/quickstart.md`
- [ ] T044 [P] Security hardening: confirm no plaintext credentials in code or logs, `.gitignore` guidance documented in USAGE.md (T041), and `cargo audit` passes (constitution Security principle)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — can start immediately
- **Foundational (Phase 2)**: Depends on Setup — BLOCKS all user stories
- **User Stories (Phase 3+)**: All depend on Foundational completion (resolver + env manager exist)
  - US1 (Phase 3), US2 (Phase 4): core resolution — sequential
  - US3 (Phase 5): depends only on resolver (T007/T020 dispatch hook)
  - US4 (Phase 6): depends on resolver + parser extensions
  - US5 (Phase 7): depends on parser + resolver for credentials
- **Polish (Final Phase)**: Depends on all desired user stories complete

### User Story Dependencies

- **User Story 1 (P1)**: Can start after Foundational — no other story dependencies
- **User Story 2 (P1)**: Depends on Foundational only; sequential after US1 for a stable MVP
- **User Story 3 (P2)**: Independently testable after the resolver chain (T027) exists
- **User Story 4 (P2)**: Depends on parser `@name` parse (T030) + store (T031); independent of US5
- **User Story 5 (P2)**: Depends on `@auth` parse (T037) + resolver; independent of US3/US4

### Within Each User Story

- Tests MUST be written and FAIL before implementation (TDD mandate)
- Models/entities before services; services before extension wiring
- Core implementation before integration
- Story complete before moving to next priority

### Parallel Opportunities

- Setup tasks T001–T004 marked [P] can run in parallel
- Foundational tests T006/T008 marked [P] can run in parallel
- US tests within a story (e.g., T024/T025) can run together
- Distinct stories (US3/US4/US5) can be implemented in parallel by separate contributors once Foundational + US1/US2 land

---

## Parallel Example: User Story 5

```bash
# Launch the two US5 tests together:
Task: "Test @auth parsing in tests/unit/request_parser_test.rs"
Task: "Test header construction in tests/unit/variables_auth_test.rs"

# After both red, implement:
Task: "Implement src/variables/auth.rs (base64 + AuthDirective + build_authorization_header)"
Task: "Add @auth parsing in src/request_parser.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup (T001–T004)
2. Complete Phase 2: Foundational (T005–T010) — resolver + env manager core
3. Complete Phase 3: User Story 1 (T011–T015)
4. **STOP and VALIDATE**: create `environments.json`, switch env, send `{{base_url}}` request
5. Deploy/demo if ready

### Incremental Delivery

1. Setup + Foundational → foundation ready
2. US1 → test independently → demo (MVP)
3. US2 (blocking resolution) → test independently → demo
4. US3 (dynamic vars) → test independently → demo
5. US4 (response vars) → test independently → demo
6. US5 (auth) → test independently → demo
7. Polish (T039–T044) → full validation gate

### Parallel Team Strategy

With multiple developers:

1. Team completes Setup + Foundational together
2. Once Foundational is done:
   - Dev A: US1 → US2 (core resolution path)
   - Dev B: US3 dynamic after T027 lands
   - Dev C: US4 response store after parser/metadata lands
   - Dev D: US5 auth after parser + resolver for credentials
3. Stories integrate independently; report/panel wiring (T022) is shared by A

---

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps task to specific user story for traceability
- Each user story is independently completable and testable
- Verify tests FAIL before implementing (TDD mandate from the constitution; CI rejects code without failing-first test)
- Run `cargo test --lib` after each task; existing 32 lib tests + `tests/unit/error_handler_test.rs` must stay green
- Handle the two documented host-API deviations without refactoring away the shims: no in-editor squiggles (FR-005 → blocking errors + panel warnings; `VariableIssue` list kept), active-env persistence in-memory (FR-002 → per-launch; `EnvironmentManager` interface is the swap point, `research.md` #2)
- Commit after each task or logical group with a Conventional Commit message
- Stop at any checkpoint to validate the story independently
- Avoid: vague tasks, same-file conflicts, cross-story dependencies that break independence

---

## Phase 8: Convergence

**Purpose**: Close the single remaining gap between the plan's stated behavior and the implemented code, identified by `/speckit.converge`.

- [x] T045 Re-read the workspace environment files (`environments.json`, `http-client.env.json`, `.env`) on each request dispatch — or expose an explicit reload path — instead of caching the loaded `EnvironmentManager` once per launch (currently `src/lib.rs` `environment_runtime()` early-returns once loaded), per `plan.md` §Storage ("read via `Worktree::read-text-file()` on each resolution (no caching)") and US1/SC-002 instant-switch intent (`partial`)
